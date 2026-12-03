//! Webcam Mirror (v0.7.0): pictures of a webcam, read with Media Foundation's source reader, turned into 128 × 64
//! black-and-white frames by the GIF Studio pipeline. Nothing is stored or sent anywhere; the camera is opened only
//! while the widget runs (Windows shows its camera light and privacy indicator) and is released when the
//! `Runner` is dropped.
#![cfg(target_os = "windows")]

use crate::widgets::{WEBCAM_FPS, WebcamSettings};
use anyhow::{Context, Result, anyhow};
use gxoled_lib::Bitmap;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::Win32::{
    Media::MediaFoundation::*,
    System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize},
};

/// Largest picture accepted from a camera (8K); anything bigger is treated as a broken media type.
const MAX_SIDE: u32 = 7680;

/// A webcam that delivers frames until it is dropped.
pub struct Runner {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    error: Arc<Mutex<String>>,
    pub frames: Receiver<Arc<Bitmap>>,
    pub live: gxoled_draw::LiveFrame,
}

/// An error that retrying will not fix (no camera, the chosen camera does not exist).
#[derive(Debug)]
pub struct NoCamera(pub String);

impl std::fmt::Display for NoCamera {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for NoCamera {}

impl Runner {
    /// Open camera `settings.camera` and start delivering frames. Returns once the camera is open (or failed).
    pub fn start(settings: WebcamSettings, turkish: bool) -> Result<Self> {
        let settings = settings.clamped();
        let stop = Arc::new(AtomicBool::new(false));
        let error = Arc::new(Mutex::new(String::new()));
        let (sender, frames, live) = crate::sources::frame_channel();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<()>>();
        let thread = {
            let stop = stop.clone();
            let error = error.clone();
            thread::Builder::new().name("gxoled-webcam".to_owned()).spawn(move || {
                // COM / Media Foundation live on this thread only, from start-up to shut-down.
                let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                let mf = unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) };
                let result = match mf {
                    Ok(()) => capture(&settings, turkish, &stop, &sender, &ready_tx),
                    Err(ref e) => Err(anyhow!("Media Foundation could not start: {e}")),
                };
                if let Err(e) = &result {
                    if let Ok(mut line) = error.lock() {
                        *line = format!("{e:#}");
                    }
                    let _ = ready_tx.send(Err(anyhow!("{e:#}")));
                }
                if mf.is_ok() {
                    let _ = unsafe { MFShutdown() };
                }
                if com.is_ok() {
                    unsafe { CoUninitialize() };
                }
            })?
        };
        let mut runner = Self { stop, thread: Some(thread), error, frames, live };
        // A missing camera is reported at once; a camera that takes longer to wake up (USB) keeps opening in the
        // background, and a later failure ends the thread (`is_alive`). The settings window never waits long.
        match ready_rx.recv_timeout(Duration::from_millis(1500)) {
            Ok(Ok(())) | Err(mpsc::RecvTimeoutError::Timeout) => Ok(runner),
            Ok(Err(e)) => {
                runner.shutdown();
                // The message of a missing camera is passed on as `NoCamera` (not worth retrying).
                let text = format!("{e:#}");
                if text.starts_with(no_camera_text(turkish)) || text.starts_with(missing_camera_text(turkish)) {
                    Err(NoCamera(text).into())
                } else {
                    Err(anyhow!(text))
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                runner.shutdown();
                Err(anyhow!(if turkish { "Kamera açılamadı." } else { "The camera could not be opened." }))
            }
        }
    }

    /// `false` once the capture thread has ended by itself (camera unplugged, taken by another app, driver error).
    pub fn is_alive(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }

    /// Why the capture stopped, if it did.
    pub fn diagnostic(&self) -> Option<String> {
        self.error.lock().ok().map(|line| line.clone()).filter(|line| !line.is_empty())
    }

    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            // ReadSample returns at the camera's frame rate, so the thread notices `stop` within a frame or two.
            // A driver that hangs must not freeze GxOled: after two seconds the thread is left to finish alone
            // (it releases the camera as soon as ReadSample returns).
            let until = Instant::now() + Duration::from_secs(2);
            while !thread.is_finished() && Instant::now() < until {
                thread::sleep(Duration::from_millis(10));
            }
            if thread.is_finished() {
                let _ = thread.join();
            }
        }
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn no_camera_text(turkish: bool) -> &'static str {
    if turkish { "Bilgisayarda kamera bulunamadı." } else { "No camera was found on this PC." }
}

fn missing_camera_text(turkish: bool) -> &'static str {
    if turkish { "Seçilen kamera yok" } else { "The chosen camera does not exist" }
}

/// The cameras Windows lists, in its order. The `IMFActivate` objects are released when the vector is dropped.
fn cameras() -> Result<Vec<IMFActivate>> {
    unsafe {
        let mut attributes: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attributes, 1)?;
        let attributes = attributes.context("no attribute store")?;
        attributes.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
        let mut list: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count = 0u32;
        MFEnumDeviceSources(&attributes, &mut list, &mut count)?;
        let mut out = Vec::new();
        if !list.is_null() {
            for i in 0..count as usize {
                // Moving each entry out keeps exactly one reference, released by the Vec.
                if let Some(activate) = std::ptr::read(list.add(i)) {
                    out.push(activate);
                }
            }
            CoTaskMemFree(Some(list as *const _));
        }
        Ok(out)
    }
}

fn capture(
    settings: &WebcamSettings,
    turkish: bool,
    stop: &AtomicBool,
    sender: &crate::sources::FrameTx,
    ready: &mpsc::Sender<Result<()>>,
) -> Result<()> {
    let list = cameras().context(if turkish { "Kameralar listelenemedi" } else { "The cameras could not be listed" })?;
    if list.is_empty() {
        return Err(anyhow!(no_camera_text(turkish)));
    }
    let index = settings.camera as usize;
    let Some(activate) = list.get(index) else {
        return Err(anyhow!(
            "{} ({} {}, {} {}).",
            missing_camera_text(turkish),
            if turkish { "seçilen" } else { "chosen" },
            index + 1,
            if turkish { "bulunan" } else { "found" },
            list.len()
        ));
    };
    let source: IMFMediaSource = unsafe { activate.ActivateObject() }
        .context(if turkish { "Kamera açılamadı (başka bir uygulama kullanıyor olabilir)" } else { "The camera could not be opened (another app may be using it)" })?;
    let result = read_frames(&source, settings, stop, sender, ready);
    unsafe {
        let _ = source.Shutdown();
        let _ = activate.ShutdownObject();
    }
    result
}

fn read_frames(
    source: &IMFMediaSource,
    settings: &WebcamSettings,
    stop: &AtomicBool,
    sender: &crate::sources::FrameTx,
    ready: &mpsc::Sender<Result<()>>,
) -> Result<()> {
    let reader = unsafe {
        let mut attributes: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attributes, 1)?;
        let attributes = attributes.context("no attribute store")?;
        // Let Media Foundation convert whatever the camera delivers (YUY2, NV12, MJPG …) to RGB32.
        attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
        MFCreateSourceReaderFromMediaSource(source, &attributes)?
    };
    let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    unsafe {
        let wanted = MFCreateMediaType()?;
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        reader.SetCurrentMediaType(stream, None, &wanted).context("the camera picture cannot be converted to RGB")?;
    }
    let (mut width, mut height, mut default_stride) = picture_format(&reader, stream)?;
    let _ = ready.send(Ok(()));
    let studio = settings.studio_settings();
    let interval = Duration::from_millis(1000 / WEBCAM_FPS as u64);
    let mut last = Instant::now() - interval;
    let mut rgba = vec![0u8; width * height * 4];
    while !stop.load(Ordering::Acquire) {
        let mut flags = 0u32;
        let mut sample: Option<IMFSample> = None;
        unsafe { reader.ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut sample)) }
            .context("the camera stopped delivering pictures")?;
        if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
            return Err(anyhow!("the camera stopped (unplugged?)"));
        }
        if flags & (MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32) != 0 {
            // The camera switched to another picture size: read the new format before touching a buffer.
            (width, height, default_stride) = picture_format(&reader, stream)?;
            rgba.resize(width * height * 4, 0);
        }
        let Some(sample) = sample else { continue }; // a stream tick without a picture
        if last.elapsed() < interval {
            continue; // the camera runs faster than the OLED needs
        }
        last = Instant::now();
        if !copy_rgba(&sample, width, height, default_stride, &mut rgba)? {
            continue;
        }
        let frame = gxoled_studio::process::render_frame(&rgba, width, height, &studio, 128, 64);
        match sender.send(Arc::new(frame)) {
            Ok(()) | Err(mpsc::TrySendError::Full(_)) => {}
            Err(mpsc::TrySendError::Disconnected(_)) => break,
        }
    }
    Ok(())
}

/// Size and default stride of the current RGB32 picture.
fn picture_format(reader: &IMFSourceReader, stream: u32) -> Result<(usize, usize, i32)> {
    unsafe {
        let current = reader.GetCurrentMediaType(stream)?;
        let size = current.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (w, h) = ((size >> 32) as u32, size as u32);
        if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
            return Err(anyhow!("unexpected camera picture size {w}×{h}"));
        }
        // A missing stride means tightly packed top-down rows.
        let stride = current.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|v| v as i32).unwrap_or((w * 4) as i32);
        Ok((w as usize, h as usize, stride))
    }
}

/// Copy one RGB32 (B, G, R, X) picture into `rgba`, top row first. `false` when the buffer is too small.
fn copy_rgba(sample: &IMFSample, width: usize, height: usize, default_stride: i32, rgba: &mut [u8]) -> Result<bool> {
    let buffer = unsafe { sample.ConvertToContiguousBuffer()? };
    // Every row read below must lie inside the buffer (a format change could otherwise make us read past it).
    let available = unsafe { buffer.GetCurrentLength()? } as usize;
    // A 2-D buffer knows its own pitch (negative for bottom-up pictures); otherwise the media type's stride.
    if let Ok(two_d) = windows::core::Interface::cast::<IMF2DBuffer>(&buffer) {
        let mut scan0: *mut u8 = std::ptr::null_mut();
        let mut pitch = 0i32;
        unsafe { two_d.Lock2D(&mut scan0, &mut pitch)? };
        let ok = !scan0.is_null()
            && pitch.unsigned_abs() as usize >= width * 4
            // The packed size of the expected picture: a buffer of a smaller picture fails this check.
            && available >= width * 4 * height;
        if ok {
            for y in 0..height {
                let row = unsafe { scan0.offset(y as isize * pitch as isize) };
                let src = unsafe { std::slice::from_raw_parts(row, width * 4) };
                bgrx_row_to_rgba(src, &mut rgba[y * width * 4..(y + 1) * width * 4]);
            }
        }
        unsafe { two_d.Unlock2D()? };
        return Ok(ok);
    }
    let mut data: *mut u8 = std::ptr::null_mut();
    let mut length = 0u32;
    unsafe { buffer.Lock(&mut data, None, Some(&mut length))? };
    let row_bytes = default_stride.unsigned_abs() as usize;
    let ok = !data.is_null() && row_bytes >= width * 4 && (length as usize) >= row_bytes * height;
    if ok {
        let all = unsafe { std::slice::from_raw_parts(data, length as usize) };
        for y in 0..height {
            // A negative stride stores the bottom row first.
            let src_row = if default_stride < 0 { height - 1 - y } else { y };
            let src = &all[src_row * row_bytes..src_row * row_bytes + width * 4];
            bgrx_row_to_rgba(src, &mut rgba[y * width * 4..(y + 1) * width * 4]);
        }
    }
    unsafe { buffer.Unlock()? };
    Ok(ok)
}

/// One row of little-endian RGB32 (bytes B, G, R, X) as opaque RGBA.
fn bgrx_row_to_rgba(src: &[u8], dst: &mut [u8]) {
    for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = 255;
    }
}

#[cfg(test)]
mod tests {
    use super::bgrx_row_to_rgba;

    #[test]
    fn rgb32_pixels_become_opaque_rgba() {
        let src = [10u8, 20, 30, 0, 1, 2, 3, 99];
        let mut dst = [0u8; 8];
        bgrx_row_to_rgba(&src, &mut dst);
        assert_eq!(dst, [30, 20, 10, 255, 3, 2, 1, 255]);
    }
}
