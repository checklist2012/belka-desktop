use std::{
    io::Cursor,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use image::{
    DynamicImage, ExtendedColorType, ImageFormat, ImageReader, Limits, RgbImage, RgbaImage,
    codecs::jpeg::JpegEncoder,
};
#[cfg(not(target_os = "macos"))]
use nokhwa::{
    Camera,
    pixel_format::RgbFormat,
    utils::{CameraIndex, RequestedFormat, RequestedFormatType},
};
use tokio::sync::mpsc;

#[cfg(target_os = "macos")]
mod mac_camera;

const CAP: usize = 52_000;
const FRAME_LIMIT: usize = 50 * 1024;
/// Per-source video byte budget (bytes/second). FPS can rise to 30 while the
/// token bucket adapts JPEG quality and drops excess frames under congestion.
const CAMERA_BUDGET: f32 = 700.0 * 1024.0;
const SCREEN_BUDGET: f32 = 900.0 * 1024.0;
const CAMERA_INTERVAL_MS: u64 = 33;
const SCREEN_FPS: u32 = 30;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Source {
    Camera,
    Screen,
}

impl Source {
    pub fn wire_kind(self) -> u8 {
        match self {
            Self::Camera => 1,
            Self::Screen => 2,
        }
    }

    fn interval(self) -> Duration {
        Duration::from_millis(match self {
            Self::Camera => CAMERA_INTERVAL_MS,
            // The screen recorder already paces frames (30 fps); do not drop
            // its freshly delivered frames with an extra timer.
            Self::Screen => 0,
        })
    }

    fn byte_budget(self) -> f32 {
        match self {
            Self::Camera => CAMERA_BUDGET,
            Self::Screen => SCREEN_BUDGET,
        }
    }

    fn max_size(self) -> (u32, u32) {
        match self {
            Self::Camera => (640, 360),
            Self::Screen => (854, 480),
        }
    }
}

pub struct Capture {
    pub source: Source,
    pub at: Instant,
    pub jpeg: Vec<u8>,
    stop: Arc<AtomicBool>,
}

impl Capture {
    pub fn active(&self) -> bool {
        !self.stop.load(Ordering::Relaxed)
    }
}

pub struct CaptureHandle {
    stop: Arc<AtomicBool>,
}

impl Drop for CaptureHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub fn list_cameras() -> Vec<(String, String)> {
    #[cfg(target_os = "macos")]
    {
        return mac_camera::list_cameras();
    }
    #[cfg(not(target_os = "macos"))]
    {
        let Ok(devices) = nokhwa::query(nokhwa::utils::ApiBackend::Auto) else {
            return Vec::new();
        };
        devices
            .into_iter()
            .enumerate()
            .map(|(index, info)| (index.to_string(), info.human_name().to_owned()))
            .collect()
    }
}

pub fn list_monitors() -> Vec<(u32, String)> {
    let Ok(monitors) = xcap::Monitor::all() else {
        return Vec::new();
    };
    monitors
        .into_iter()
        .enumerate()
        .map(|(index, monitor)| {
            let id = monitor.id().unwrap_or(index as u32);
            let name = monitor
                .name()
                .unwrap_or_else(|_| format!("Monitor {}", index + 1));
            let width = monitor.width().unwrap_or(0);
            let height = monitor.height().unwrap_or(0);
            (id, format!("{name} ({width}×{height})"))
        })
        .collect()
}

pub fn start(
    source: Source,
    camera_index: u32,
    frames: mpsc::Sender<Capture>,
    ended: impl FnOnce(Source) + Send + 'static,
) -> std::io::Result<CaptureHandle> {
    start_monitor(source, camera_index, u32::MAX, frames, ended)
}

pub fn start_monitor(
    source: Source,
    camera_index: u32,
    monitor_id: u32,
    frames: mpsc::Sender<Capture>,
    ended: impl FnOnce(Source) + Send + 'static,
) -> std::io::Result<CaptureHandle> {
    let stop = Arc::new(AtomicBool::new(false));
    let quit = stop.clone();
    let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<Result<(), String>>(1);
    std::thread::Builder::new()
        .name("belka-capture".into())
        .spawn(move || {
            let mut frames = Sender {
                source,
                frames,
                stop: quit.clone(),
                last: None,
                scaled: Vec::new(),
                jpeg_scratch: Vec::new(),
                budget_tokens: source.byte_budget(),
                budget_at: Instant::now(),
            };
            let result = match source {
                Source::Camera => camera(&mut frames, camera_index, &ready_tx),
                Source::Screen => screen(&mut frames, monitor_id, &ready_tx),
            };
            if let Err(error) = result {
                let _ = ready_tx.send(Err(error));
                return;
            }
            if !quit.load(Ordering::Relaxed) {
                ended(source);
            }
        })?;
    // The macOS camera permission prompt is asynchronous; allow enough time
    // for the person to respond before giving up on the capture thread.
    match ready_rx.recv_timeout(Duration::from_secs(45)) {
        Ok(Ok(())) => Ok(CaptureHandle { stop }),
        Ok(Err(message)) => {
            stop.store(true, Ordering::Relaxed);
            Err(std::io::Error::new(std::io::ErrorKind::Other, message))
        }
        Err(_) => {
            stop.store(true, Ordering::Relaxed);
            Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "Camera did not start in time",
            ))
        }
    }
}

struct Sender {
    source: Source,
    frames: mpsc::Sender<Capture>,
    stop: Arc<AtomicBool>,
    last: Option<Instant>,
    /// Reused RGB buffer for downscaled frames (avoids ~1 MB allocation/frame).
    scaled: Vec<u8>,
    /// Reused JPEG scratch buffer.
    jpeg_scratch: Vec<u8>,
    /// Continuous token bucket (bytes) shared by quality adaptation and drops.
    budget_tokens: f32,
    budget_at: Instant,
}

impl Sender {
    fn active(&self) -> bool {
        !self.stop.load(Ordering::Relaxed) && !self.frames.is_closed()
    }

    fn due(&self) -> bool {
        self.last
            .is_none_or(|last| last.elapsed() >= self.source.interval())
    }

    fn send(&mut self, input: DynamicImage) {
        if !self.active() {
            return;
        }
        let image = input.into_rgb8();
        let (max_width, max_height) = self.source.max_size();
        let (width, height) = fit_rgb_into(&image, max_width, max_height, &mut self.scaled);
        if self.jpeg_scratch.capacity() < FRAME_LIMIT {
            self.jpeg_scratch.reserve(FRAME_LIMIT);
        }
        let rate = self.source.byte_budget();
        let budget_now = Instant::now();
        self.budget_tokens = (self.budget_tokens
            + budget_now.duration_since(self.budget_at).as_secs_f32() * rate)
            .min(rate);
        self.budget_at = budget_now;
        // Low token budget => encode at lower JPEG quality first instead of
        // waiting for the shrink path, preserving frame rate at the same bytes/s.
        let quality = if self.budget_tokens < rate * 0.45 { 40 } else { 60 };
        if !encode_scaled(
            &mut self.scaled,
            width,
            height,
            quality,
            &mut self.jpeg_scratch,
        ) {
            return;
        }
        let frame_len = self.jpeg_scratch.len() as f32;
        if frame_len > self.budget_tokens {
            // Budget exhausted for this instant: drop the frame (the receiver
            // keeps the previous one) instead of exceeding the traffic profile.
            return;
        }
        // Timestamp after encoding: relay drops frames older than MAX_FRAME_AGE.
        let now = Instant::now();
        if !self.active() {
            return;
        }
        let jpeg = std::mem::take(&mut self.jpeg_scratch);
        match self.frames.try_send(Capture {
            source: self.source,
            at: now,
            jpeg,
            stop: self.stop.clone(),
        }) {
            Ok(()) => {
                self.budget_tokens -= frame_len;
                self.last = Some(now);
            }
            Err(mpsc::error::TrySendError::Full(capture)) => {
                // Recycle the buffer and refund budget; try_send returns the frame.
                self.jpeg_scratch = capture.jpeg;
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {}
        }
    }
}

#[cfg(target_os = "macos")]
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
}

#[cfg(target_os = "macos")]
fn ensure_camera_permission() -> Result<(), String> {
    if nokhwa::nokhwa_check() {
        return Ok(());
    }
    let (tx, rx) = std::sync::mpsc::sync_channel::<bool>(1);
    nokhwa::nokhwa_initialize(move |granted| {
        let _ = tx.send(granted);
    });
    match rx.recv_timeout(Duration::from_secs(30)) {
        Ok(true) => Ok(()),
        Ok(false) => Err("Camera access was not granted. Allow Belka in System Settings → Privacy & Security → Camera.".into()),
        Err(_) => Err("Camera permission request timed out".into()),
    }
}

#[cfg(target_os = "macos")]
fn screen_reset_marker() -> std::path::PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        let mut path = std::path::PathBuf::from(home);
        path.push("Library/Application Support/Belka");
        path.push("screen_capture_reset_v1");
        path
    } else {
        std::env::temp_dir().join("belka-screen-capture-reset-v1")
    }
}

/// Checks Screen Recording access. Older ad-hoc builds stored a cdhash-based
/// TCC requirement that stops matching after any rebuild, while System
/// Settings keeps showing the toggle as enabled. Clearing only our own stale
/// entry once (then asking again) lets macOS prompt and store the stable
/// identifier requirement used since 0.9.9. The marker prevents repeated
/// resets from wiping a grant that is merely waiting for an app restart.
#[cfg(target_os = "macos")]
fn ensure_screen_capture_access() -> Result<(), String> {
    unsafe {
        if CGPreflightScreenCaptureAccess() {
            return Ok(());
        }
        let marker = screen_reset_marker();
        if !marker.exists() {
            let reset = std::process::Command::new("/usr/bin/tccutil")
                .args(["reset", "ScreenCapture", "space.djparkour.belka.desktop"])
                .output();
            if reset.is_ok_and(|output| output.status.success()) {
                if let Some(parent) = marker.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&marker, b"1");
            }
        }
        let granted_now = CGRequestScreenCaptureAccess();
        if granted_now || CGPreflightScreenCaptureAccess() {
            Ok(())
        } else {
            Err("Screen capture access was not granted. Allow Belka in System Settings → Privacy & Security → Screen Recording, then restart Belka.".into())
        }
    }
}

fn camera(
    frames: &mut Sender,
    camera_index: u32,
    ready: &std::sync::mpsc::SyncSender<Result<(), String>>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        return mac_camera::camera(frames, camera_index, ready);
    }
    #[cfg(not(target_os = "macos"))]
    {
    use nokhwa::utils::{CameraFormat, FrameFormat, Resolution};
    #[cfg(target_os = "macos")]
    ensure_camera_permission()?;
    let index = if camera_index == u32::MAX {
        CameraIndex::Index(0)
    } else {
        CameraIndex::Index(camera_index)
    };
    let mut opened: Option<Camera> = None;
    let mut last_error = String::from("No supported camera format was found");
    'formats: for format in [
        FrameFormat::MJPEG,
        FrameFormat::YUYV,
        FrameFormat::NV12,
        FrameFormat::GRAY,
    ] {
        for resolution in [
            Resolution::new(640, 360),
            Resolution::new(640, 480),
            Resolution::new(1280, 720),
        ] {
            let wanted = CameraFormat::new(resolution, format, 15);
            let request = RequestedFormat::new::<RgbFormat>(RequestedFormatType::Closest(wanted));
            match Camera::new(index.clone(), request) {
                Ok(mut camera) => {
                    if let Err(error) = camera.open_stream() {
                        last_error = error.to_string();
                        continue;
                    }
                    opened = Some(camera);
                    break 'formats;
                }
                Err(error) => last_error = error.to_string(),
            }
        }
    }
    let Some(mut camera) = opened else {
        return Err(last_error);
    };
    if !frames.active() {
        let _ = camera.stop_stream();
        let _ = ready.send(Ok(()));
        return Ok(());
    }
    if ready.send(Ok(())).is_err() {
        let _ = camera.stop_stream();
        return Ok(());
    }
    let mut decode_failures = 0u32;
    while frames.active() {
        let Ok(frame) = camera.frame() else {
            break;
        };
        if !frames.due() {
            continue;
        }
        let Ok(decoded) = frame.decode_image::<RgbFormat>() else {
            decode_failures += 1;
            if decode_failures >= 8 {
                break;
            }
            continue;
        };
        decode_failures = 0;
        let (width, height) = decoded.dimensions();
        if let Some(rgb) = RgbImage::from_raw(width, height, decoded.into_raw()) {
            frames.send(DynamicImage::ImageRgb8(rgb));
        }
    }
    let _ = camera.stop_stream();
    Ok(())
    }
}

fn screen(
    frames: &mut Sender,
    monitor_id: u32,
    ready: &std::sync::mpsc::SyncSender<Result<(), String>>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    ensure_screen_capture_access()?;
    let monitors = xcap::Monitor::all().map_err(|e| e.to_string())?;
    let monitor = monitors
        .iter()
        .find(|monitor| monitor.id().ok() == Some(monitor_id))
        .or_else(|| {
            monitors
                .iter()
                .find(|monitor| monitor.is_primary().unwrap_or(false))
        })
        .or_else(|| monitors.first())
        .ok_or_else(|| "No display is available for capture".to_owned())?;
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let recorder = {
        let options = xcap::VideoRecorderOptions::default()
            .fps(SCREEN_FPS)
            .output_size(xcap::OutputSize::Logical)
            .channel_capacity(1);
        monitor.video_recorder_with_options(options)
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let recorder = monitor.video_recorder();
    let (capture, input) = match recorder {
        Ok(pair) => pair,
        Err(error) => {
            #[cfg(target_os = "macos")]
            {
                // ScreenCaptureKit can be unavailable on some macOS setups even
                // with permission granted; CGWindowList capture is a slower but
                // reliable fallback for sharing a screen.
                return screen_fallback(frames, monitor, ready, error.to_string());
            }
            #[cfg(not(target_os = "macos"))]
            {
                return Err(error.to_string());
            }
        }
    };
    if let Err(error) = capture.start() {
        #[cfg(target_os = "macos")]
        {
            return screen_fallback(frames, monitor, ready, error.to_string());
        }
        #[cfg(not(target_os = "macos"))]
        {
            return Err(error.to_string());
        }
    }
    if !frames.active() {
        let _ = capture.stop();
        let _ = ready.send(Ok(()));
        return Ok(());
    }
    if ready.send(Ok(())).is_err() {
        let _ = capture.stop();
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    let mut last_capture = Instant::now();
    while frames.active() {
        let frame = match input.recv_timeout(Duration::from_millis(100)) {
            Ok(frame) => frame,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                // ScreenCaptureKit may stop delivering samples when windows
                // lose focus. Periodic direct capture keeps the stream alive.
                #[cfg(target_os = "macos")]
                if last_capture.elapsed() >= Duration::from_millis(500) {
                    if let Ok(image) = monitor.capture_image() {
                        if image.width() > 0 && image.height() > 0 {
                            frames.send(DynamicImage::ImageRgba8(image));
                            last_capture = Instant::now();
                        }
                    }
                }
                continue;
            },
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        };
        #[cfg(target_os = "macos")]
        { last_capture = Instant::now(); }
        if !frames.due() {
            continue;
        }
        if let Some(rgba) = RgbaImage::from_raw(frame.width, frame.height, frame.raw) {
            frames.send(DynamicImage::ImageRgba8(rgba));
        }
    }
    let _ = capture.stop();
    Ok(())
}

#[cfg(target_os = "macos")]
fn screen_fallback(
    frames: &mut Sender,
    monitor: &xcap::Monitor,
    ready: &std::sync::mpsc::SyncSender<Result<(), String>>,
    setup_error: String,
) -> Result<(), String> {
    // Take the first frame before reporting ready so permission/tool errors
    // are surfaced cleanly instead of "capture ended" immediately after start.
    let first = monitor
        .capture_image()
        .map_err(|error| format!("{setup_error}: {error}"))?;
    if first.width() == 0 || first.height() == 0 {
        return Err("Screen capture returned an empty image".to_string());
    }
    if !frames.active() {
        let _ = ready.send(Ok(()));
        return Ok(());
    }
    if ready.send(Ok(())).is_err() {
        return Ok(());
    }
    frames.send(DynamicImage::ImageRgba8(first));
    while frames.active() {
        std::thread::sleep(Duration::from_millis(40));
        if !frames.active() {
            break;
        }
        match monitor.capture_image() {
            Ok(image) if image.width() > 0 && image.height() > 0 => {
                frames.send(DynamicImage::ImageRgba8(image));
            }
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
    Ok(())
}

/// Nearest-neighbour fit into a reusable RGB buffer. Returns output dimensions.
fn fit_rgb_into(
    image: &RgbImage,
    max_width: u32,
    max_height: u32,
    dst: &mut Vec<u8>,
) -> (u32, u32) {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        dst.clear();
        return (width, height);
    }
    if width <= max_width && height <= max_height {
        dst.clear();
        dst.extend_from_slice(image.as_raw());
        return (width, height);
    }
    let scale =
        (f64::from(max_width) / f64::from(width)).min(f64::from(max_height) / f64::from(height));
    let scaled_width = ((f64::from(width) * scale).round() as u32).max(1);
    let scaled_height = ((f64::from(height) * scale).round() as u32).max(1);
    let src = image.as_raw();
    dst.clear();
    dst.resize((scaled_width as usize) * (scaled_height as usize) * 3, 0);
    for y in 0..scaled_height {
        let sy = ((u64::from(y) * u64::from(height)) / u64::from(scaled_height)) as usize;
        let src_row = sy * width as usize * 3;
        let dst_row = y as usize * scaled_width as usize * 3;
        for x in 0..scaled_width {
            let sx = ((u64::from(x) * u64::from(width)) / u64::from(scaled_width)) as usize;
            let si = src_row + sx * 3;
            let di = dst_row + x as usize * 3;
            dst[di..di + 3].copy_from_slice(&src[si..si + 3]);
        }
    }
    (scaled_width, scaled_height)
}

fn shrink_rgb(src: &[u8], width: u32, height: u32, nw: u32, nh: u32) -> Vec<u8> {
    let mut out = vec![0u8; (nw as usize) * (nh as usize) * 3];
    for y in 0..nh {
        let sy = ((u64::from(y) * u64::from(height)) / u64::from(nh)) as usize;
        let src_row = sy * width as usize * 3;
        let dst_row = y as usize * nw as usize * 3;
        for x in 0..nw {
            let sx = ((u64::from(x) * u64::from(width)) / u64::from(nw)) as usize;
            let si = src_row + sx * 3;
            let di = dst_row + x as usize * 3;
            out[di..di + 3].copy_from_slice(&src[si..si + 3]);
        }
    }
    out
}

fn encode_raw(pixels: &[u8], width: u32, height: u32, quality: u8, buffer: &mut Vec<u8>) -> bool {
    buffer.clear();
    JpegEncoder::new_with_quality(&mut *buffer, quality)
        .encode(pixels, width, height, ExtendedColorType::Rgb8)
        .is_ok()
}

/// Encodes the already-fitted RGB buffer into `buffer`. Shrinks in place only
/// for pathological frames that exceed the JPEG budget.
fn encode_scaled(
    pixels: &mut Vec<u8>,
    mut width: u32,
    mut height: u32,
    first_quality: u8,
    buffer: &mut Vec<u8>,
) -> bool {
    if !encode_raw(pixels, width, height, first_quality, buffer) {
        return false;
    }
    if buffer.len() > FRAME_LIMIT && first_quality > 30 && !encode_raw(pixels, width, height, 30, buffer) {
        return false;
    }
    let mut attempts = 0;
    while buffer.len() > FRAME_LIMIT && attempts < 3 {
        attempts += 1;
        let nw = ((width as f32 * 0.66).round() as u32).max(1);
        let nh = ((height as f32 * 0.66).round() as u32).max(1);
        *pixels = shrink_rgb(pixels, width, height, nw, nh);
        width = nw;
        height = nh;
        if !encode_raw(pixels, width, height, 30, buffer) {
            return false;
        }
    }
    buffer.len() <= CAP
}

fn frame_signature(pixels: &[u8], width: u32, height: u32) -> [u8; 144] {
    let mut signature = [0u8; 144];
    if width == 0 || height == 0 {
        return signature;
    }
    let row_len = (width as usize) * 3;
    for gy in 0..9u32 {
        let y = ((gy * 2 + 1) * height / 18).min(height - 1) as usize;
        for gx in 0..16u32 {
            let x = ((gx * 2 + 1) * width / 32).min(width - 1) as usize;
            let i = y * row_len + x * 3;
            let r = pixels[i];
            let g = pixels[i + 1];
            let b = pixels[i + 2];
            signature[(gy * 16 + gx) as usize] =
                ((u16::from(r) * 77 + u16::from(g) * 150 + u16::from(b) * 29) >> 8) as u8;
        }
    }
    signature
}

fn signature_similar(previous: &[u8; 144], current: &[u8; 144]) -> bool {
    let mut diff = 0u32;
    for (a, b) in previous.iter().zip(current.iter()) {
        diff += u32::from(a.abs_diff(*b));
    }
    diff / 144 <= 3
}

#[cfg(test)]
fn compress(input: DynamicImage, source: Source) -> Option<(Vec<u8>, [u8; 144])> {
    let image = input.into_rgb8();
    let (max_width, max_height) = source.max_size();
    let mut scaled = Vec::new();
    let (width, height) = fit_rgb_into(&image, max_width, max_height, &mut scaled);
    let signature = frame_signature(&scaled, width, height);
    let mut jpeg = Vec::new();
    encode_scaled(&mut scaled, width, height, 50, &mut jpeg).then_some((jpeg, signature))
}

pub fn decode(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if bytes.len() > CAP + 2048 || !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Jpeg);
    let mut limits = Limits::default();
    limits.max_image_width = Some(1920);
    limits.max_image_height = Some(1080);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    Some((width, height, image.into_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_jpeg_is_bounded_and_decodable() {
        let (width, height) = (1280, 720);
        let input = RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([(x * y) as u8, (x ^ y) as u8, ((x + y) * 57) as u8])
        });
        let (encoded, _) = compress(DynamicImage::ImageRgb8(input), Source::Camera).unwrap();
        assert!(encoded.len() <= CAP);
        let (width, height, pixels) = decode(&encoded).unwrap();
        assert!(width <= 640 && height <= 360);
        assert_eq!(pixels.len(), (width * height * 4) as usize);
        let (screen, _) = compress(
            DynamicImage::ImageRgb8(RgbImage::new(1920, 1080)),
            Source::Screen,
        )
        .unwrap();
        assert!(screen.len() <= CAP);
        let (width, height, _) = decode(&screen).unwrap();
        assert!(width <= 854 && height <= 480);
    }

    #[test]
    fn rejects_jpeg_larger_than_the_frame_dimensions() {
        let image = RgbImage::new(1921, 16);
        let mut bytes = Vec::new();
        JpegEncoder::new(&mut bytes).encode_image(&image).unwrap();
        assert!(decode(&bytes).is_none());
    }
}
