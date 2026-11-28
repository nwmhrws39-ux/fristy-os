//! Volume / mute for the default render and capture endpoints through the
//! documented Core Audio `IAudioEndpointVolume`, plus output device listing.

use fristy_core::platform::PlatformError;
use serde::Serialize;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;

fn err(e: windows::core::Error) -> PlatformError {
    PlatformError::Api(e.message().to_string())
}

fn endpoint(flow: EDataFlow) -> Result<IAudioEndpointVolume, PlatformError> {
    crate::wallpaper::ensure_com();
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(err)?;
        let dev = en.GetDefaultAudioEndpoint(flow, eMultimedia).map_err(err)?;
        dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).map_err(err)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioState {
    pub volume_percent: Option<u8>,
    pub muted: Option<bool>,
    pub mic_muted: Option<bool>,
    pub output_device: Option<String>,
}

pub fn state() -> AudioState {
    let out = endpoint(eRender).ok();
    let mic = endpoint(eCapture).ok();
    AudioState {
        volume_percent: out.as_ref().and_then(|e| unsafe { e.GetMasterVolumeLevelScalar().ok() }).map(|v| (v * 100.0).round() as u8),
        muted: out.as_ref().and_then(|e| unsafe { e.GetMute().ok() }).map(|b| b.as_bool()),
        mic_muted: mic.as_ref().and_then(|e| unsafe { e.GetMute().ok() }).map(|b| b.as_bool()),
        output_device: default_output_name(),
    }
}

pub fn set_volume(percent: u8) -> Result<(), PlatformError> {
    let e = endpoint(eRender)?;
    unsafe { e.SetMasterVolumeLevelScalar(percent.min(100) as f32 / 100.0, std::ptr::null()).map_err(err) }
}

pub fn set_muted(muted: bool) -> Result<(), PlatformError> {
    let e = endpoint(eRender)?;
    unsafe { e.SetMute(muted, std::ptr::null()).map_err(err) }
}

pub fn set_mic_muted(muted: bool) -> Result<(), PlatformError> {
    let e = endpoint(eCapture)?;
    unsafe { e.SetMute(muted, std::ptr::null()).map_err(err) }
}

fn default_output_name() -> Option<String> {
    crate::wallpaper::ensure_com();
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        let store = dev.OpenPropertyStore(STGM_READ).ok()?;
        let v = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
        let s = windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc(&v).ok()?;
        let out = s.to_string().ok();
        CoTaskMemFree(Some(s.0 as *const _));
        out
    }
}
