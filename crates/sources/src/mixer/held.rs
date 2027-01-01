//! The devices and programs that Windows has now, held on to so that they can be read and changed. It is made anew when one
//! comes or goes, and takes its ears along when it is let go of.
use super::ear::{Ear, OURS};
use super::{Mixed, Todo, Voice, names, policy};
use crate::notices::plain;
use std::sync::mpsc::Sender;
use windows::Win32::Foundation::{CloseHandle, PROPERTYKEY};
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};
use windows::core::*;

const LONGEST_NAME: usize = 80;
/// PKEY_Device_FriendlyName, whose own place in the bindings would add a large part of them.
const DEVICE_NAME: PROPERTYKEY =
    PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
/// PKEY_FileDescription, for the same reason.
const WHAT_IT_IS: PROPERTYKEY =
    PROPERTYKEY { fmtid: GUID::from_u128(0x0cef7d53_fa64_11d1_a203_0000f81fedee), pid: 3 };

struct Device {
    id: String,
    name: String,
    microphone: bool,
    used: bool,
    volume: IAudioEndpointVolume,
    ear: Option<IAudioEndpointVolumeCallback>,
    /// Of an output, with the ear for programs that begin to play on it.
    programs: Option<(IAudioSessionManager2, IAudioSessionNotification)>,
}

/// What a program has opened to play something. It can have several, also on several outputs.
struct Stream {
    file: String,
    name: String,
    control: IAudioSessionControl2,
    volume: ISimpleAudioVolume,
    ear: Option<IAudioSessionEvents>,
}

pub struct Held {
    all: IMMDeviceEnumerator,
    ear: Option<IMMNotificationClient>,
    devices: Vec<Device>,
    streams: Vec<Stream>,
    /// Goes along with each change, for the ears.
    mark: GUID,
}

impl Drop for Held {
    fn drop(&mut self) {
        unsafe {
            for s in &self.streams {
                let _ = s.ear.as_ref().map(|e| s.control.UnregisterAudioSessionNotification(e));
            }
            for d in &self.devices {
                let _ = d.ear.as_ref().map(|e| d.volume.UnregisterControlChangeNotify(e));
                let _ = d.programs.as_ref().map(|(m, e)| m.UnregisterSessionNotification(e));
            }
            let _ = self.ear.as_ref().map(|e| self.all.UnregisterEndpointNotificationCallback(e));
        }
    }
}

/// A text that Windows made for us and wants back.
fn taken(t: PWSTR) -> String {
    unsafe {
        let out = t.to_string().unwrap_or_default();
        CoTaskMemFree(Some(t.0 as _));
        out
    }
}

fn id_of(d: &IMMDevice) -> Result<String> {
    unsafe { d.GetId() }.map(taken)
}

/// As Windows Settings calls it, such as "Speakers (USB Audio)".
fn device_name(d: &IMMDevice) -> Option<String> {
    let text = unsafe {
        PropVariantToStringAlloc(&d.OpenPropertyStore(STGM_READ).ok()?.GetValue(&DEVICE_NAME).ok()?)
    };
    text.ok().map(|t| plain(&taken(t), LONGEST_NAME)).filter(|t| !t.is_empty())
}

/// The file of a program that runs. `None`: it has ended, or Windows itself plays.
fn file_of(process: u32) -> Option<String> {
    if process == 0 {
        return None;
    }
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let (mut path, mut long) = ([0u16; 1024], 1024);
        let got = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut long);
        let _ = CloseHandle(p);
        got.ok().map(|_| String::from_utf16_lossy(&path[..long as usize]))
    }
}

/// What the file says that it is, such as "Google Chrome", or else its name without the ending.
fn program_name(file: &str) -> String {
    let says = || unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(file), None).ok()?;
        item.GetString(&WHAT_IT_IS).ok().map(taken)
    };
    let says = says().map(|t| plain(&t, LONGEST_NAME)).filter(|t| !t.is_empty());
    says.unwrap_or_else(|| stem(file).into())
}

fn stem(file: &str) -> &str {
    let name = file.rsplit('\\').next().unwrap_or(file);
    name.rsplit_once('.').map_or(name, |n| n.0)
}

impl Held {
    /// `own`: where the ears ring. `None`: nobody listens, because it is only for one change.
    pub fn new(own: Option<&Sender<Todo>>) -> Result<Held> {
        Held::of(&[eRender, eCapture], own, OURS)
    }

    /// Without the programs, and nobody listens. Other ears hear of each change, also those of a mixer that is open.
    pub fn outputs() -> Result<Held> {
        Held::of(&[eRender], None, GUID::zeroed())
    }

    fn of(flows: &[EDataFlow], own: Option<&Sender<Todo>>, mark: GUID) -> Result<Held> {
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let ear = own.map(|o| IMMNotificationClient::from(Ear(o.clone())));
            if let Some(e) = &ear {
                all.RegisterEndpointNotificationCallback(e)?;
            }
            let mut held = Held { all, ear, devices: vec![], streams: vec![], mark };
            for &flow in flows {
                let used = held.used(flow, eMultimedia);
                let some = held.all.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
                // One that is unplugged at this very moment is left out.
                let found = (0..some.GetCount()?).filter_map(|i| some.Item(i).ok());
                for d in found.collect::<Vec<_>>() {
                    let _ = held.add(&d, flow == eCapture, used.as_deref(), own);
                }
            }
            Ok(held)
        }
    }

    fn used(&self, flow: EDataFlow, role: ERole) -> Option<String> {
        unsafe { self.all.GetDefaultAudioEndpoint(flow, role) }.and_then(|d| id_of(&d)).ok()
    }

    fn add(
        &mut self,
        d: &IMMDevice,
        microphone: bool,
        used: Option<&str>,
        own: Option<&Sender<Todo>>,
    ) -> Result<()> {
        unsafe {
            let id = id_of(d)?;
            let volume: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?;
            let ear = own.map(|o| IAudioEndpointVolumeCallback::from(Ear(o.clone())));
            let ear = ear.filter(|e| volume.RegisterControlChangeNotify(e).is_ok());
            let mut programs = None;
            if !microphone && self.mark == OURS {
                let m: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
                let begins = own.map(|o| IAudioSessionNotification::from(Ear(o.clone())));
                let begins = begins.filter(|e| m.RegisterSessionNotification(e).is_ok());
                // Windows only says that a program begins after it was asked once which ones there are.
                let some = m.GetSessionEnumerator()?;
                for i in 0..some.GetCount()? {
                    let stream = some.GetSession(i).and_then(|c| self.stream(&c, own));
                    self.streams.extend(stream.ok().flatten());
                }
                programs = begins.map(|e| (m, e));
            }
            let name = device_name(d).unwrap_or_else(|| "Without a name".into());
            let used = used == Some(&id);
            self.devices.push(Device { id, name, microphone, used, volume, ear, programs });
            Ok(())
        }
    }

    /// `None`: Windows' own sounds, or a program that is gone.
    fn stream(&self, c: &IAudioSessionControl, own: Option<&Sender<Todo>>) -> Result<Option<Stream>> {
        unsafe {
            let control: IAudioSessionControl2 = c.cast()?;
            // S_OK means yes here.
            if control.GetState()? == AudioSessionStateExpired
                || control.IsSystemSoundsSession() == HRESULT(0)
            {
                return Ok(None);
            }
            let Some(file) = file_of(control.GetProcessId()?) else { return Ok(None) };
            let known = self.streams.iter().find(|s| s.file == file).map(|s| s.name.clone());
            let name = known.unwrap_or_else(|| program_name(&file));
            let ear = own.map(|o| IAudioSessionEvents::from(Ear(o.clone())));
            let ear = ear.filter(|e| control.RegisterAudioSessionNotification(e).is_ok());
            Ok(Some(Stream { file, name, volume: control.cast()?, control, ear }))
        }
    }

    pub fn mixed(&self) -> Mixed {
        let of = |microphone: bool| {
            let its = self.devices.iter().filter(|d| d.microphone == microphone);
            its.filter_map(|d| unsafe {
                Some(Voice {
                    id: d.id.clone(),
                    name: d.name.clone(),
                    level: d.volume.GetMasterVolumeLevelScalar().ok()?,
                    muted: d.volume.GetMute().ok()?.as_bool(),
                    on: d.used,
                })
            })
            .collect()
        };
        let streams = self.streams.iter().filter_map(|s| unsafe {
            Some(Voice {
                id: s.file.clone(),
                name: s.name.clone(),
                level: s.volume.GetMasterVolume().ok()?,
                muted: s.volume.GetMute().ok()?.as_bool(),
                on: s.control.GetState().ok()? == AudioSessionStateActive,
            })
        });
        let (outputs, microphones) = (names::short(of(false)), names::short(of(true)));
        Mixed { programs: together(streams), outputs, microphones }
    }

    /// False: Windows refused, or it is not there any more.
    pub fn level(&self, id: &str, to: f32) -> bool {
        unsafe {
            let devices = self.devices.iter().filter(|d| d.id == id);
            let devices = devices.map(|d| d.volume.SetMasterVolumeLevelScalar(to, &self.mark).is_ok());
            let streams = self.streams.iter().filter(|s| s.file == id);
            worked(devices.chain(streams.map(|s| s.volume.SetMasterVolume(to, &self.mark).is_ok())))
        }
    }

    pub fn mute(&self, id: &str) -> bool {
        let now = self.mixed();
        let all = [&now.programs, &now.outputs, &now.microphones];
        let Some(on) = all.into_iter().flatten().find(|v| v.id == id).map(|v| !v.muted) else { return false };
        unsafe {
            let devices = self.devices.iter().filter(|d| d.id == id);
            let devices = devices.map(|d| d.volume.SetMute(on, &self.mark).is_ok());
            let streams = self.streams.iter().filter(|s| s.file == id);
            worked(devices.chain(streams.map(|s| s.volume.SetMute(on, &self.mark).is_ok())))
        }
    }

    /// Calls go along, unless the person has another device for them.
    pub fn choose(&self, id: &str) -> bool {
        let Some(d) = self.devices.iter().find(|d| d.id == id) else { return false };
        let flow = if d.microphone { eCapture } else { eRender };
        let along = self.used(flow, eCommunications) == self.used(flow, eMultimedia);
        let roles = [eConsole, eMultimedia, eCommunications];
        policy::choose(id, if along { &roles } else { &roles[..2] }).is_ok()
    }
}

/// Whether there was one, and all went well. Not `all`, which would stop at the first one that did not.
fn worked(all: impl Iterator<Item = bool>) -> bool {
    all.fold(None, |w, one| Some(w.unwrap_or(true) && one)).unwrap_or(false)
}

/// One for each program, by their names. It plays when one of its streams does, and is as loud as that one.
fn together(all: impl Iterator<Item = Voice>) -> Vec<Voice> {
    let mut out: Vec<Voice> = vec![];
    for v in all {
        match out.iter_mut().find(|o| o.id == v.id) {
            Some(o) if v.on && !o.on => *o = v,
            Some(_) => {}
            None => out.push(v),
        }
    }
    out.sort_by_cached_key(|v| (v.name.to_lowercase(), v.id.clone()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_there_once_and_as_loud_as_what_it_plays() {
        let one = |id: &str, level, on| Voice { id: id.into(), name: id.into(), level, on, muted: false };
        let all = [one("b", 0.5, false), one("B2", 1.0, true), one("a", 0.1, false), one("b", 0.7, true)];
        assert_eq!(
            together(all.into_iter()),
            [one("a", 0.1, false), one("b", 0.7, true), one("B2", 1.0, true)]
        );
    }

    #[test]
    fn a_program_without_a_word_about_itself_has_the_name_of_its_file() {
        assert_eq!((stem(r"C:\Games\My.Game.exe"), stem("plain")), ("My.Game", "plain"));
        assert!(worked([true, true].into_iter()) && !worked([false, true].into_iter()));
        assert!(!worked([].into_iter()), "there was none");
    }

    /// Needs a sound output. Sets what is set already, so nobody hears a difference.
    #[test]
    #[ignore]
    fn what_windows_has() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        let held = Held::new(Some(&tx)).unwrap();
        let all = held.mixed();
        println!("{all:#?}");
        let used = all.outputs.iter().find(|o| o.on).expect("an output is in use");
        assert!(held.level(&used.id, used.level) && !held.level("nothing", 0.5));
        assert!(all.programs.iter().all(|p| held.level(&p.id, p.level)));
        assert!(held.choose(&used.id));
        assert_eq!(held.mixed(), all);
    }
}
