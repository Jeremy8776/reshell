//! The volume of the sound output that is in use. Windows calls us when it changes, also from elsewhere.
use super::{News, Same, latest, tell};
use std::sync::mpsc::{Receiver, Sender};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::*;
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Todo {
    Watch(bool),
    Volume(u8),
    Mute(bool),
    /// Another output is in use now.
    Output,
}

impl Same for Todo {
    fn same(&self, later: &Todo) -> bool {
        matches!((self, later), (Todo::Volume(_), Todo::Volume(_)) | (Todo::Output, Todo::Output))
    }
}

/// Marks our own changes. News about them would only be late, and pull a slider back under the hand.
const OURS: GUID = GUID::from_u128(0x6f0c1e52_8f0b_4c55_9d7e_2f1b0a7d4c31);

fn percent(level: f32) -> u8 {
    (level * 100.0).round().clamp(0.0, 100.0) as u8
}

#[implement(IAudioEndpointVolumeCallback)]
struct Heard;
impl IAudioEndpointVolumeCallback_Impl for Heard_Impl {
    fn OnNotify(&self, n: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(n) = unsafe { n.as_ref() }
            && n.guidEventContext != OURS
        {
            let (volume, muted) = (Some(percent(n.fMasterVolume)), Some(n.bMuted.as_bool()));
            tell(News::Sound { volume, muted });
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct Outputs(Sender<Todo>);
impl IMMNotificationClient_Impl for Outputs_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eMultimedia {
            let _ = self.0.send(Todo::Output);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

/// The output in use. Stops listening when it is dropped.
struct Output {
    volume: IAudioEndpointVolume,
    heard: Option<IAudioEndpointVolumeCallback>,
    name: Option<String>,
}

/// As Windows Settings calls it, such as "Speakers (USB Audio)".
fn name(device: &IMMDevice) -> Option<String> {
    // PKEY_Device_FriendlyName, whose own place in the bindings would add a large part of them.
    const NAME: PROPERTYKEY =
        PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
    unsafe {
        let text = PropVariantToStringAlloc(&device.OpenPropertyStore(STGM_READ).ok()?.GetValue(&NAME).ok()?);
        let text = text.ok()?;
        let out = text.to_string().ok().filter(|t| !t.is_empty());
        CoTaskMemFree(Some(text.0 as _));
        out
    }
}

impl Output {
    fn find(all: &IMMDeviceEnumerator, listen: bool) -> Result<Output> {
        unsafe {
            let device = all.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let heard = listen.then(|| IAudioEndpointVolumeCallback::from(Heard));
            if let Some(h) = &heard {
                volume.RegisterControlChangeNotify(h)?;
            }
            Ok(Output { volume, heard, name: name(&device) })
        }
    }
    fn tell(&self) {
        let volume = unsafe { self.volume.GetMasterVolumeLevelScalar() }.ok().map(percent);
        let muted = unsafe { self.volume.GetMute() }.ok().map(|m| m.as_bool());
        tell(News::Sound { volume, muted });
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if let Some(h) = &self.heard {
            let _ = unsafe { self.volume.UnregisterControlChangeNotify(h) };
        }
    }
}

pub fn work(line: Receiver<Todo>, own: Sender<Todo>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let made: Result<IMMDeviceEnumerator> = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL);
        let Ok(all) = made else { return };
        let outputs = IMMNotificationClient::from(Outputs(own));
        let (mut watching, mut output): (bool, Option<Output>) = (false, None);
        while let Ok(first) = line.recv() {
            for t in latest(first, &line) {
                match t {
                    Todo::Watch(on) if on != watching => {
                        watching = on;
                        let _ = if on {
                            all.RegisterEndpointNotificationCallback(&outputs)
                        } else {
                            all.UnregisterEndpointNotificationCallback(&outputs)
                        };
                        output = on.then(|| look(&all)).flatten();
                    }
                    Todo::Watch(_) => {}
                    Todo::Output if watching => {
                        // The old one first, or its callback would speak for the new one.
                        drop(output.take());
                        output = look(&all);
                    }
                    Todo::Output => {}
                    Todo::Volume(_) | Todo::Mute(_) => {
                        // Someone can click just before the panel closes.
                        let other = if output.is_none() { Output::find(&all, false).ok() } else { None };
                        let Some(o) = output.as_ref().or(other.as_ref()) else { continue };
                        let done = match t {
                            Todo::Volume(v) => o.volume.SetMasterVolumeLevelScalar(v as f32 / 100.0, &OURS),
                            Todo::Mute(m) => o.volume.SetMute(m, &OURS),
                            _ => Ok(()),
                        };
                        if done.is_err() {
                            o.tell();
                        }
                    }
                }
            }
        }
    }
}

/// Find the output, say how loud it is, and listen to it.
fn look(all: &IMMDeviceEnumerator) -> Option<Output> {
    let found = Output::find(all, true).ok();
    match &found {
        Some(o) => {
            o.tell();
            tell(News::Output(o.name.clone()));
        }
        None => {
            tell(News::Sound { volume: None, muted: None });
            tell(News::Output(None));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a sound output. Sets what is set already, so nobody hears a difference.
    #[test]
    #[ignore]
    fn the_output_takes_a_level() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let o = Output::find(&all, true).unwrap();
            let (was, muted) = (o.volume.GetMasterVolumeLevelScalar().unwrap(), o.volume.GetMute().unwrap());
            o.volume.SetMasterVolumeLevelScalar(was, &OURS).unwrap();
            o.volume.SetMute(muted.as_bool(), &OURS).unwrap();
            println!("{:?}", o.name);
            assert!((o.volume.GetMasterVolumeLevelScalar().unwrap() - was).abs() < 0.005);
        }
    }
}
