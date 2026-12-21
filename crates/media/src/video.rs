use std::{
    io::Cursor,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use image::{
    DynamicImage, ImageFormat, ImageReader, Limits, RgbImage, RgbaImage, codecs::jpeg::JpegEncoder,
    imageops::FilterType,
};
use nokhwa::{
    Camera,
    pixel_format::RgbFormat,
    utils::{CameraIndex, RequestedFormat, RequestedFormatType},
};
use tokio::sync::mpsc;

const CAP: usize = 52_000;
const FRAME_LIMIT: usize = 40 * 1024;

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
            Self::Camera => 66,
            Self::Screen => 90,
        })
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
    let Ok(devices) = nokhwa::query(nokhwa::utils::ApiBackend::Auto) else {
        return Vec::new();
    };
    devices
        .into_iter()
        .enumerate()
        .map(|(index, info)| (index.to_string(), info.human_name().to_owned()))
        .collect()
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
                previous: Vec::new(),
                last: None,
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
    match ready_rx.recv_timeout(Duration::from_secs(10)) {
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
    previous: Vec<u8>,
    last: Option<Instant>,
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
        let Some(jpeg) = compress(input, self.source) else {
            return;
        };
        // Timestamp after encoding: relay drops frames older than MAX_FRAME_AGE.
        let now = Instant::now();
        if !self.active()
            || self.previous == jpeg
                && self
                    .last
                    .is_some_and(|last| now.duration_since(last) < Duration::from_millis(900))
        {
            return;
        }
        if self
            .frames
            .try_send(Capture {
                source: self.source,
                at: now,
                jpeg: jpeg.clone(),
                stop: self.stop.clone(),
            })
            .is_ok()
        {
            self.last = Some(now);
            self.previous = jpeg;
        }
    }
}

fn camera(
    frames: &mut Sender,
    camera_index: u32,
    ready: &std::sync::mpsc::SyncSender<Result<(), String>>,
) -> Result<(), String> {
    use nokhwa::utils::{CameraFormat, FrameFormat, Resolution};
    let index = if camera_index == u32::MAX {
        CameraIndex::Index(0)
    } else {
        CameraIndex::Index(camera_index)
    };
    let mut opened: Option<Camera> = None;
    let mut last_error = String::from("No supported camera format was found");
    for format in [
        FrameFormat::MJPEG,
        FrameFormat::YUYV,
        FrameFormat::NV12,
        FrameFormat::GRAY,
    ] {
        let wanted = CameraFormat::new(Resolution::new(640, 360), format, 30);
        let request = RequestedFormat::new::<RgbFormat>(RequestedFormatType::Closest(wanted));
        match Camera::new(index.clone(), request) {
            Ok(mut camera) => {
                if let Err(error) = camera.open_stream() {
                    last_error = error.to_string();
                    continue;
                }
                opened = Some(camera);
                break;
            }
            Err(error) => last_error = error.to_string(),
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
    while frames.active() {
        let Ok(frame) = camera.frame() else {
            break;
        };
        if !frames.due() {
            continue;
        }
        let Ok(decoded) = frame.decode_image::<RgbFormat>() else {
            break;
        };
        let (width, height) = decoded.dimensions();
        if let Some(rgb) = RgbImage::from_raw(width, height, decoded.into_raw()) {
            frames.send(DynamicImage::ImageRgb8(rgb));
        }
    }
    let _ = camera.stop_stream();
    Ok(())
}

fn screen(
    frames: &mut Sender,
    monitor_id: u32,
    ready: &std::sync::mpsc::SyncSender<Result<(), String>>,
) -> Result<(), String> {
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
    let (capture, input) = monitor.video_recorder().map_err(|e| e.to_string())?;
    capture.start().map_err(|e| e.to_string())?;
    if !frames.active() {
        let _ = capture.stop();
        let _ = ready.send(Ok(()));
        return Ok(());
    }
    if ready.send(Ok(())).is_err() {
        let _ = capture.stop();
        return Ok(());
    }
    while frames.active() {
        let frame = match input.recv_timeout(Duration::from_millis(100)) {
            Ok(frame) => frame,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        };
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

fn fit_within(image: RgbImage, max_width: u32, max_height: u32) -> RgbImage {
    let (width, height) = image.dimensions();
    if width <= max_width && height <= max_height {
        return image;
    }
    let scale = (f64::from(max_width) / f64::from(width))
        .min(f64::from(max_height) / f64::from(height));
    let scaled_width = ((f64::from(width) * scale).round() as u32).max(1);
    let scaled_height = ((f64::from(height) * scale).round() as u32).max(1);
    image::imageops::resize(
        &image,
        scaled_width,
        scaled_height,
        FilterType::Nearest,
    )
}

fn encode_jpeg(image: &RgbImage, quality: u8) -> Option<Vec<u8>> {
    let mut buffer = Vec::new();
    JpegEncoder::new_with_quality(&mut buffer, quality)
        .encode_image(image)
        .ok()?;
    Some(buffer)
}

fn compress(input: DynamicImage, source: Source) -> Option<Vec<u8>> {
    let (max_width, max_height) = source.max_size();
    let mut image = fit_within(input.into_rgb8(), max_width, max_height);
    let mut jpeg = encode_jpeg(&image, 50)?;
    if jpeg.len() > FRAME_LIMIT {
        jpeg = encode_jpeg(&image, 30)?;
    }
    let mut attempts = 0;
    while jpeg.len() > FRAME_LIMIT && attempts < 3 {
        attempts += 1;
        let width = ((image.width() as f32 * 0.66).round() as u32).max(1);
        let height = ((image.height() as f32 * 0.66).round() as u32).max(1);
        image = image::imageops::resize(&image, width, height, FilterType::Nearest);
        jpeg = encode_jpeg(&image, 30)?;
    }
    (jpeg.len() <= CAP).then_some(jpeg)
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
        let encoded = compress(DynamicImage::ImageRgb8(input), Source::Camera).unwrap();
        assert!(encoded.len() <= CAP);
        let (width, height, pixels) = decode(&encoded).unwrap();
        assert!(width <= 640 && height <= 360);
        assert_eq!(pixels.len(), (width * height * 4) as usize);
        let screen = compress(DynamicImage::ImageRgb8(RgbImage::new(1920, 1080)), Source::Screen)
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
