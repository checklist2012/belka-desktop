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
            Self::Camera => 71,
            Self::Screen => 91,
        })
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

pub fn start(
    source: Source,
    camera_index: u32,
    frames: mpsc::Sender<Capture>,
    ended: impl FnOnce(Source) + Send + 'static,
) -> std::io::Result<CaptureHandle> {
    let stop = Arc::new(AtomicBool::new(false));
    let quit = stop.clone();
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
            match source {
                Source::Camera => camera(&mut frames, camera_index),
                Source::Screen => screen(&mut frames),
            }
            if !quit.load(Ordering::Relaxed) {
                ended(source);
            }
        })?;
    Ok(CaptureHandle { stop })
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
        let now = Instant::now();
        let Some(jpeg) = compress(input) else {
            return;
        };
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

fn camera(frames: &mut Sender, camera_index: u32) {
    use nokhwa::utils::{CameraFormat, FrameFormat, Resolution};
    let wanted = CameraFormat::new(Resolution::new(1280, 720), FrameFormat::MJPEG, 30);
    let request = RequestedFormat::new::<RgbFormat>(RequestedFormatType::Closest(wanted));
    let Ok(mut camera) = Camera::new(CameraIndex::Index(camera_index), request) else {
        return;
    };
    if !frames.active() || camera.open_stream().is_err() {
        return;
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
}

fn screen(frames: &mut Sender) {
    let Ok(monitors) = xcap::Monitor::all() else {
        return;
    };
    let Some(monitor) = monitors
        .iter()
        .find(|monitor| monitor.is_primary().unwrap_or(false))
        .or_else(|| monitors.first())
    else {
        return;
    };
    let Ok((capture, input)) = monitor.video_recorder() else {
        return;
    };
    if !frames.active() || capture.start().is_err() {
        return;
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
}

fn compress(input: DynamicImage) -> Option<Vec<u8>> {
    let image = input.resize(960, 540, FilterType::Triangle).into_rgb8();
    let mut buffer = Vec::new();
    for (width, height, quality) in [
        (960, 540, 66),
        (720, 405, 54),
        (480, 270, 42),
        (320, 180, 34),
    ] {
        buffer.clear();
        if image.width() <= width && image.height() <= height {
            JpegEncoder::new_with_quality(&mut buffer, quality)
                .encode_image(&image)
                .ok()?;
        } else {
            let scaled =
                DynamicImage::ImageRgb8(image.clone()).resize(width, height, FilterType::Triangle);
            JpegEncoder::new_with_quality(&mut buffer, quality)
                .encode_image(&scaled)
                .ok()?;
        }
        if buffer.len() <= CAP {
            return Some(buffer);
        }
    }
    None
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
        let encoded = compress(DynamicImage::ImageRgb8(input)).unwrap();
        assert!(encoded.len() <= CAP);
        let (width, height, pixels) = decode(&encoded).unwrap();
        assert!(width <= 960 && height <= 540);
        assert_eq!(pixels.len(), (width * height * 4) as usize);
    }

    #[test]
    fn rejects_jpeg_larger_than_the_frame_dimensions() {
        let image = RgbImage::new(1921, 16);
        let mut bytes = Vec::new();
        JpegEncoder::new(&mut bytes).encode_image(&image).unwrap();
        assert!(decode(&bytes).is_none());
    }
}
