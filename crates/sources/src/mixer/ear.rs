//! Hears from Windows that something about the sound is different. Its calls come on threads of Windows, so nothing is done here
//! but to pass on that there is something to look at.
use super::Todo;
use std::sync::mpsc::Sender;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::core::*;

/// Goes along with our own changes, to know them again.
pub const OURS: GUID = GUID::from_u128(0x3b0e8a51_7c1d_4f26_a0b7_5d2c9e6f1a84);

#[implement(
    IMMNotificationClient,
    IAudioSessionNotification,
    IAudioSessionEvents,
    IAudioEndpointVolumeCallback
)]
pub(super) struct Ear(pub Sender<Todo>);

impl Ear {
    fn say(&self, t: Todo) -> Result<()> {
        let _ = self.0.send(t);
        Ok(())
    }
}

impl IMMNotificationClient_Impl for Ear_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.say(Todo::Look)
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.say(Todo::Look)
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        self.say(Todo::Look)
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        self.say(Todo::Look)
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        // There are many of them, and hardly ever is it the name.
        Ok(())
    }
}

impl IAudioEndpointVolumeCallback_Impl for Ear_Impl {
    fn OnNotify(&self, n: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        let ours = unsafe { n.as_ref() }.is_some_and(|n| n.guidEventContext == OURS);
        if ours { Ok(()) } else { self.say(Todo::Levels) }
    }
}

impl IAudioSessionNotification_Impl for Ear_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Result<()> {
        self.say(Todo::Look)
    }
}

impl IAudioSessionEvents_Impl for Ear_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, by: *const GUID) -> Result<()> {
        if unsafe { by.as_ref() } == Some(&OURS) { Ok(()) } else { self.say(Todo::Levels) }
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnStateChanged(&self, to: AudioSessionState) -> Result<()> {
        self.say(if to == AudioSessionStateExpired { Todo::Look } else { Todo::Levels })
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> {
        self.say(Todo::Look)
    }
}
