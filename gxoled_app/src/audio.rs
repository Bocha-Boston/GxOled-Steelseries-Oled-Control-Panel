//! The default sound output of Windows for the Volume widget (v0.9.0): master volume, mute and the peak level of
//! each channel (Core Audio: `IAudioEndpointVolume`, `IAudioMeterInformation`). Read only; GxOled never changes
//! the volume.
#![cfg(target_os = "windows")]

use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};

/// One reading.
pub struct Reading {
    /// 0..=1.
    pub level: f32,
    pub muted: bool,
    /// Linear peak per channel since the previous reading, 0..=1.
    pub peaks: Vec<f32>,
}

/// The default output device, opened on the calling thread.
pub struct Output {
    enumerator: IMMDeviceEnumerator,
    id: String,
    volume: IAudioEndpointVolume,
    meter: IAudioMeterInformation,
}

/// Join the thread to COM's multithreaded apartment (once per thread; a second call is harmless).
pub fn init_thread() {
    // S_FALSE (already joined) and RPC_E_CHANGED_MODE (the thread chose another apartment) both leave COM usable.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

fn default_id(enumerator: &IMMDeviceEnumerator) -> windows::core::Result<(windows::Win32::Media::Audio::IMMDevice, String)> {
    unsafe {
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let raw = device.GetId()?;
        let id = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0 as *const _));
        Ok((device, id))
    }
}

impl Output {
    pub fn open() -> windows::core::Result<Output> {
        unsafe {
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let (device, id) = default_id(&enumerator)?;
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let meter: IAudioMeterInformation = device.Activate(CLSCTX_ALL, None)?;
            Ok(Output { enumerator, id, volume, meter })
        }
    }

    /// Whether Windows now sends the sound to another device (headphones plugged in, a new default chosen).
    pub fn changed(&self) -> bool {
        default_id(&self.enumerator).map_or(true, |(_, id)| id != self.id)
    }

    pub fn read(&self) -> windows::core::Result<Reading> {
        unsafe {
            let level = self.volume.GetMasterVolumeLevelScalar()?;
            let muted = self.volume.GetMute()?.as_bool();
            let channels = self.meter.GetMeteringChannelCount()?.min(8) as usize;
            let mut peaks = vec![0.0f32; channels];
            if channels > 0 {
                self.meter.GetChannelsPeakValues(&mut peaks)?;
            }
            Ok(Reading { level, muted, peaks })
        }
    }
}
