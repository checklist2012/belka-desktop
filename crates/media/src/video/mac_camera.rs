use super::{ensure_camera_permission, Sender};
use std::{
    ffi::{c_char, c_void},
    ptr::null,
    sync::{mpsc, Mutex},
    time::{Duration, Instant},
};
use objc2::{
    class, define_class, msg_send,
    rc::{autoreleasepool, Retained},
    runtime::{AnyObject, Bool, NSObjectProtocol},
    AnyThread, DefinedClass,
};
use objc2_core_media::CMSampleBuffer;
use objc2_core_video::{
    kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA,
    kCVPixelFormatType_420YpCbCr8BiPlanarFullRange, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
    CVPixelBuffer, CVPixelBufferGetBaseAddress, CVPixelBufferGetBaseAddressOfPlane,
    CVPixelBufferGetBytesPerRow, CVPixelBufferGetBytesPerRowOfPlane, CVPixelBufferGetHeight,
    CVPixelBufferGetPixelFormatType, CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress,
    CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
};
use objc2_foundation::{NSArray, NSNumber, NSObject, NSString};
use image::RgbImage;

#[repr(C)]
struct CMVideoDimensions {
    width: i32,
    height: i32,
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMVideoFormatDescriptionGetDimensions(desc: *mut c_void) -> CMVideoDimensions;
}

unsafe extern "C" {
    fn dispatch_queue_create(label: *const c_char, attr: *const c_void) -> *mut AnyObject;
    fn dispatch_release(object: *mut AnyObject);
}

const DEVICE_TYPES: [&str; 5] = [
    "AVCaptureDeviceTypeBuiltInUltraWideCamera",
    "AVCaptureDeviceTypeBuiltInWideAngleCamera",
    "AVCaptureDeviceTypeBuiltInTelephotoCamera",
    "AVCaptureDeviceTypeBuiltInTrueDepthCamera",
    "AVCaptureDeviceTypeExternal",
];

fn discovery_devices() -> Option<Retained<NSArray<AnyObject>>> {
    let strings: Vec<Retained<NSString>> = DEVICE_TYPES
        .iter()
        .map(|name| NSString::from_str(name))
        .collect();
    let types = NSArray::from_retained_slice(&strings);
    let media = NSString::from_str("vide");
    let session: Option<Retained<AnyObject>> = unsafe {
        msg_send![
            class!(AVCaptureDeviceDiscoverySession),
            discoverySessionWithDeviceTypes: &*types,
            mediaType: &*media,
            position: 0isize
        ]
    };
    let session = session?;
    unsafe { msg_send![&*session, devices] }
}

pub fn list_cameras() -> Vec<(String, String)> {
    autoreleasepool(|_| {
        let Some(devices) = discovery_devices() else {
            return Vec::new();
        };
        let mut cameras = Vec::new();
        for index in 0..devices.count() {
            let device = devices.objectAtIndex(index);
            let name: Option<Retained<NSString>> =
                unsafe { msg_send![&*device, localizedName] };
            cameras.push((
                index.to_string(),
                name.map(|value| value.to_string()).unwrap_or_default(),
            ));
        }
        cameras
    })
}

fn choose_format(device: &AnyObject) -> Option<(Retained<AnyObject>, i32, i32)> {
    let formats: Option<Retained<NSArray<AnyObject>>> = unsafe { msg_send![device, formats] };
    let formats = formats?;
    let mut best: Option<(Retained<AnyObject>, i32, i32)> = None;
    let mut best_score = i64::MAX;
    for index in 0..formats.count() {
        let format = formats.objectAtIndex(index);
        let desc: *mut c_void = unsafe { msg_send![&*format, formatDescription] };
        if desc.is_null() {
            continue;
        }
        let dims = unsafe { CMVideoFormatDescriptionGetDimensions(desc) };
        if dims.width <= 0 || dims.height <= 0 {
            continue;
        }
        let ranges: Option<Retained<NSArray<AnyObject>>> =
            unsafe { msg_send![&*format, videoSupportedFrameRateRanges] };
        if ranges.as_ref().is_none_or(|ranges| ranges.count() == 0) {
            continue;
        }
        let (w, h) = (dims.width, dims.height);
        let mut score = i64::from(w - 640).abs() + i64::from(h - 360).abs();
        // Prefer landscape and reasonable webcam sizes; 640×480 scores 120
        // while 1280×720 scores 1000, so the built-in camera stays light.
        if w < h {
            score += 10_000;
        }
        if w < 320 || h < 240 {
            score += 5_000;
        }
        if score < best_score {
            best_score = score;
            best = Some((format, w, h));
        }
    }
    best
}

fn set_active_format(device: &AnyObject, format: &AnyObject) -> bool {
    let mut error: *mut AnyObject = std::ptr::null_mut();
    let locked: Bool = unsafe { msg_send![device, lockForConfiguration: &mut error] };
    if !locked.as_bool() || !error.is_null() {
        return false;
    }
    let key = NSString::from_str("activeFormat");
    let _: () = unsafe { msg_send![device, setValue: format, forKey: &*key] };
    let _: () = unsafe { msg_send![device, unlockForConfiguration] };
    true
}

struct CameraDelegateIvars {
    tx: mpsc::SyncSender<RgbImage>,
    last: Mutex<Option<Instant>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "BelkaCameraOutput"]
    #[ivars = CameraDelegateIvars]
    struct CameraDelegate;

    unsafe impl NSObjectProtocol for CameraDelegate {}

    impl CameraDelegate {
    #[unsafe(method(captureOutput:didOutputSampleBuffer:fromConnection:))]
    #[allow(non_snake_case)]
    unsafe fn capture_output(
        &self,
        _output: &AnyObject,
        sample_buffer: &CMSampleBuffer,
        _connection: &AnyObject,
    ) {
        let Some(pixel_buffer) = (unsafe { sample_buffer.image_buffer() }) else {
            return;
        };
        {
            let Ok(mut last) = self.ivars().last.lock() else {
                return;
            };
            // 30 fps throttle: the desktop encoder adapts JPEG quality inside
            // its byte budget, so motion stays smooth without traffic growth.
            if last.is_some_and(|at| at.elapsed() < Duration::from_millis(33)) {
                return;
            }
            *last = Some(Instant::now());
        }
        if let Some(image) = unsafe { pixel_buffer_to_rgb(&pixel_buffer) } {
            // Latest frame wins; if the encoder is still busy the new frame
            // is simply skipped rather than queueing latency.
            let _ = self.ivars().tx.try_send(image);
        }
    }
    }
);

impl CameraDelegate {
    fn new(tx: mpsc::SyncSender<RgbImage>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(CameraDelegateIvars {
            tx,
            last: Mutex::new(None),
        });
        unsafe { msg_send![super(this), init] }
    }
}

unsafe fn bgra_to_rgb(pixel_buffer: &CVPixelBuffer) -> Option<RgbImage> {
    let width = CVPixelBufferGetWidth(pixel_buffer);
    let height = CVPixelBufferGetHeight(pixel_buffer);
    if width == 0 || height == 0 {
        return None;
    }
    let stride = CVPixelBufferGetBytesPerRow(pixel_buffer);
    if stride < width.saturating_mul(4) {
        return None;
    }
    let base = CVPixelBufferGetBaseAddress(pixel_buffer);
    if base.is_null() {
        return None;
    }
    let data = std::slice::from_raw_parts(base.cast::<u8>(), stride.checked_mul(height)?);
    let mut out = vec![0u8; width.checked_mul(height)?.checked_mul(3)?];
    for y in 0..height {
        let src = &data[y * stride..y * stride + width * 4];
        let dst = &mut out[y * width * 3..(y + 1) * width * 3];
        for x in 0..width {
            let s = x * 4;
            let d = x * 3;
            dst[d] = src[s + 2];
            dst[d + 1] = src[s + 1];
            dst[d + 2] = src[s];
        }
    }
    RgbImage::from_raw(width as u32, height as u32, out)
}

unsafe fn biplanar_to_rgb(pixel_buffer: &CVPixelBuffer, full_range: bool) -> Option<RgbImage> {
    let width = CVPixelBufferGetWidth(pixel_buffer);
    let height = CVPixelBufferGetHeight(pixel_buffer);
    if width == 0 || height == 0 {
        return None;
    }
    let luma_stride = CVPixelBufferGetBytesPerRowOfPlane(pixel_buffer, 0);
    let chroma_stride = CVPixelBufferGetBytesPerRowOfPlane(pixel_buffer, 1);
    let luma_base = CVPixelBufferGetBaseAddressOfPlane(pixel_buffer, 0);
    let chroma_base = CVPixelBufferGetBaseAddressOfPlane(pixel_buffer, 1);
    if luma_base.is_null() || chroma_base.is_null() || luma_stride < width {
        return None;
    }
    let chroma_width = width.div_ceil(2);
    if chroma_stride < chroma_width * 2 {
        return None;
    }
    let luma_len = (height - 1).checked_mul(luma_stride)?.checked_add(width)?;
    let chroma_len = (height.div_ceil(2) - 1)
        .checked_mul(chroma_stride)?
        .checked_add(chroma_width * 2)?;
    let luma = std::slice::from_raw_parts(luma_base.cast::<u8>(), luma_len);
    let chroma = std::slice::from_raw_parts(chroma_base.cast::<u8>(), chroma_len);
    let mut out = vec![0u8; width.checked_mul(height)?.checked_mul(3)?];
    for y in 0..height {
        let luma_row = &luma[y * luma_stride..y * luma_stride + width];
        let chroma_row =
            &chroma[(y / 2) * chroma_stride..(y / 2) * chroma_stride + chroma_width * 2];
        let dst_row = &mut out[y * width * 3..(y + 1) * width * 3];
        for x in 0..width {
            let yy = f32::from(luma_row[x]);
            let cb = f32::from(chroma_row[(x / 2) * 2]) - 128.0;
            let cr = f32::from(chroma_row[(x / 2) * 2 + 1]) - 128.0;
            let (luma_v, r_v, g_v, b_v) = if full_range {
                (yy, 1.402, -0.344_136, -0.714_136)
            } else {
                ((yy - 16.0) * 1.164_383_6, 1.596_027, -0.391_762, -0.812_968)
            };
            let r = (luma_v + r_v * cr).round().clamp(0.0, 255.0) as u8;
            let g = (luma_v + g_v * cb + b_v * cr).round().clamp(0.0, 255.0) as u8;
            let b = if full_range {
                (luma_v + 1.772 * cb).round().clamp(0.0, 255.0) as u8
            } else {
                (luma_v + 2.017_232 * cb).round().clamp(0.0, 255.0) as u8
            };
            let d = x * 3;
            dst_row[d] = r;
            dst_row[d + 1] = g;
            dst_row[d + 2] = b;
        }
    }
    RgbImage::from_raw(width as u32, height as u32, out)
}

unsafe fn pixel_buffer_to_rgb(pixel_buffer: &CVPixelBuffer) -> Option<RgbImage> {
    let format = CVPixelBufferGetPixelFormatType(pixel_buffer);
    if format != kCVPixelFormatType_32BGRA
        && format != kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
        && format != kCVPixelFormatType_420YpCbCr8BiPlanarFullRange
    {
        return None;
    }
    if CVPixelBufferLockBaseAddress(pixel_buffer, CVPixelBufferLockFlags::ReadOnly) != 0 {
        return None;
    }
    let result = if format == kCVPixelFormatType_32BGRA {
        bgra_to_rgb(pixel_buffer)
    } else {
        biplanar_to_rgb(
            pixel_buffer,
            format == kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
        )
    };
    CVPixelBufferUnlockBaseAddress(pixel_buffer, CVPixelBufferLockFlags::ReadOnly);
    result
}

pub fn camera(
    frames: &mut Sender,
    camera_index: u32,
    ready: &std::sync::mpsc::SyncSender<Result<(), String>>,
) -> Result<(), String> {
    ensure_camera_permission()?;
    let (device, _format, width, height) = autoreleasepool(|_| -> Result<_, String> {
        let devices = discovery_devices().ok_or_else(|| "No camera is available".to_string())?;
        let count = devices.count();
        if count == 0 {
            return Err("No camera is available".to_string());
        }
        let index = if camera_index == u32::MAX {
            0
        } else {
            camera_index as usize
        };
        if index >= count {
            return Err(format!("Camera {index} was not found"));
        }
        let device = devices.objectAtIndex(index);
        let (format, width, height) =
            choose_format(&device).ok_or_else(|| "No supported camera format was found".to_string())?;
        set_active_format(&device, &format);
        Ok((device, format, width, height))
    })?;
    let _ = (width, height);

    let mut error: *mut AnyObject = std::ptr::null_mut();
    let input: Option<Retained<AnyObject>> = unsafe {
        msg_send![
            class!(AVCaptureDeviceInput),
            deviceInputWithDevice: &*device,
            error: &mut error
        ]
    };
    let input = input
        .filter(|_| error.is_null())
        .ok_or_else(|| "Could not open the selected camera".to_string())?;

    let session: Retained<AnyObject> = unsafe { msg_send![class!(AVCaptureSession), new] };
    let can_add_input: Bool = unsafe { msg_send![&*session, canAddInput: &*input] };
    if !can_add_input.as_bool() {
        return Err("The camera input was rejected by AVFoundation".to_string());
    }
    unsafe {
        let _: () = msg_send![&*session, beginConfiguration];
        let _: () = msg_send![&*session, addInput: &*input];
    }

    let output: Retained<AnyObject> = unsafe { msg_send![class!(AVCaptureVideoDataOutput), new] };
    let number = NSNumber::numberWithUnsignedInt(kCVPixelFormatType_32BGRA as u32);
    let key: &AnyObject = unsafe {
        &*(kCVPixelBufferPixelFormatTypeKey as *const _ as *const AnyObject)
    };
    let settings: Option<Retained<AnyObject>> = unsafe {
        msg_send![
            class!(NSDictionary),
            dictionaryWithObject: &*number,
            forKey: key
        ]
    };
    if let Some(settings) = settings {
        unsafe {
            let _: () = msg_send![&*output, setVideoSettings: &*settings];
        }
    }
    let _: () = unsafe { msg_send![&*output, setAlwaysDiscardsLateVideoFrames: Bool::YES] };
    let can_add_output: Bool = unsafe { msg_send![&*session, canAddOutput: &*output] };
    if !can_add_output.as_bool() {
        return Err("The camera output was rejected by AVFoundation".to_string());
    }

    let (frame_tx, frame_rx) = mpsc::sync_channel::<RgbImage>(2);
    let delegate = CameraDelegate::new(frame_tx);
    let queue = unsafe { dispatch_queue_create(c"BelkaCameraCapture".as_ptr(), null()) };
    if queue.is_null() {
        return Err("Could not create the camera capture queue".to_string());
    }
    let queue_ref: &AnyObject = unsafe { &*queue };
    unsafe {
        let _: () =
            msg_send![&*output, setSampleBufferDelegate: &*delegate, queue: queue_ref];
        let _: () = msg_send![&*session, addOutput: &*output];
        let _: () = msg_send![&*session, commitConfiguration];
        let _: () = msg_send![&*session, startRunning];
    }
    let running: Bool = unsafe { msg_send![&*session, isRunning] };
    if !running.as_bool() {
        unsafe {
            dispatch_release(queue);
        }
        return Err("The camera session did not start".to_string());
    }
    if !frames.active() {
        unsafe {
            let _: () = msg_send![&*session, stopRunning];
            dispatch_release(queue);
        }
        let _ = ready.send(Ok(()));
        return Ok(());
    }
    if ready.send(Ok(())).is_err() {
        unsafe {
            let _: () = msg_send![&*session, stopRunning];
            dispatch_release(queue);
        }
        return Ok(());
    }
    while frames.active() {
        match frame_rx.recv_timeout(Duration::from_millis(100)) {
            Ok(image) => frames.send(image::DynamicImage::ImageRgb8(image)),
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    unsafe {
        let _: () = msg_send![&*session, stopRunning];
        dispatch_release(queue);
    }
    drop(delegate);
    drop(output);
    drop(input);
    drop(session);
    Ok(())
}
