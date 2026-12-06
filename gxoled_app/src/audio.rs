//! The default sound output of Windows for the Volume widget (v0.9.0): master volume, mute and the peak level of
//! each channel (Core Audio: `IAudioEndpointVolume`, `IAudioMeterInformation`). Read only; GxOled never changes
//! the volume. Since v1.1.0 also the list of outputs the audio visualizer can listen to (Media page).
#![cfg(target_os = "windows")]

use std::sync::mpsc::{self, Receiver};

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, STGM_READ};
use windows::core::GUID;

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

fn default_id(enumerator: &IMMDeviceEnumerator) -> windows::core::Result<(IMMDevice, String)> {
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

/// An output (render endpoint) of Windows that the audio visualizer can listen to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputInfo {
    /// Endpoint ID (`IMMDevice::GetId`): what the helper's `--audio-output` takes.
    pub id: String,
    /// The name Windows shows, e.g. "Speakers (Realtek(R) Audio)".
    pub name: String,
    /// The default output of Windows.
    pub default: bool,
}

/// `PKEY_Device_FriendlyName` (functiondiscoverykeys_devpkey.h), defined here instead of enabling the whole
/// FunctionDiscovery API of the `windows` crate.
const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };

fn device_id(device: &IMMDevice) -> Option<String> {
    unsafe {
        let raw = device.GetId().ok()?;
        let id = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        id.filter(|id| !id.is_empty())
    }
}

fn friendly_name(device: &IMMDevice) -> Option<String> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let mut value = store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME).ok()?;
        let text = PropVariantToStringAlloc(&value);
        let _ = PropVariantClear(&mut value);
        let text = text.ok()?;
        let name = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const _));
        name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty())
    }
}

/// The active outputs, the default one first, then in Windows' order; empty when Core Audio cannot be used. Call
/// on a thread that joined COM (`init_thread`).
pub fn render_outputs() -> Vec<OutputInfo> {
    unsafe {
        let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else {
            return Vec::new();
        };
        let default = default_id(&enumerator).map(|(_, id)| id).unwrap_or_default();
        let Ok(collection) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else {
            return Vec::new();
        };
        let count = collection.GetCount().unwrap_or(0).min(32);
        let mut list = Vec::new();
        for i in 0..count {
            let Ok(device) = collection.Item(i) else { continue };
            let Some(id) = device_id(&device) else { continue };
            let name = friendly_name(&device).unwrap_or_else(|| id.clone());
            list.push(OutputInfo { default: id == default, id, name });
        }
        // Stable: the default output first, the others keep Windows' order.
        list.sort_by_key(|o| !o.default);
        list
    }
}

/// List the outputs on a short-lived thread of its own: COM joins the multithreaded apartment there, not on the
/// caller's thread (the main thread's file dialogs need a single-threaded one), and the caller never waits. If the
/// thread cannot start, the channel just closes: no list this time.
pub fn scan_outputs() -> Receiver<Vec<OutputInfo>> {
    let (tx, rx) = mpsc::channel();
    let _ = std::thread::Builder::new().name("gxoled-audio-outputs".into()).spawn(move || {
        let joined = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        // Every COM object of the scan is released when `render_outputs` returns.
        let list = render_outputs();
        if joined {
            unsafe { CoUninitialize() };
        }
        let _ = tx.send(list);
    });
    rx
}
