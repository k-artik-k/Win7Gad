use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};

#[derive(Debug, Clone, Default)]
pub struct AudioMetrics {
    pub volume_percent: u8,
    pub muted: bool,
    pub available: bool,
}

fn with_endpoint_volume<F, R>(f: F) -> Option<R>
where
    F: FnOnce(&IAudioEndpointVolume) -> windows::core::Result<R>,
{
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let vol: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        f(&vol).ok()
    }
}

pub fn sample_audio() -> AudioMetrics {
    with_endpoint_volume(|v| unsafe {
        let scalar = v.GetMasterVolumeLevelScalar()?;
        let muted = v.GetMute()?.as_bool();
        Ok(AudioMetrics {
            volume_percent: (scalar * 100.0).round().clamp(0.0, 100.0) as u8,
            muted,
            available: true,
        })
    })
    .unwrap_or_default()
}

pub fn set_master_volume_percent(pct: u8) {
    let scalar = (pct.min(100) as f32) / 100.0;
    let _ = with_endpoint_volume(|v| unsafe { v.SetMasterVolumeLevelScalar(scalar, std::ptr::null()) });
}

pub fn toggle_master_mute() {
    let _ = with_endpoint_volume(|v| unsafe {
        let cur = v.GetMute()?.as_bool();
        v.SetMute(!cur, std::ptr::null())
    });
}
