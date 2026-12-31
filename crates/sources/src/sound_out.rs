//! The sound output in use, as Windows shows it to a program: who plays on it, whether anything can be heard, and the sound itself.
//!
//! Invariants:
//! - The sound goes to whoever calls [`Capture::read`], in the small buffer of that call, and nowhere else.
//! - Everything that Windows was asked to call is taken back when it is dropped.
use super::sound::Todo;
use std::sync::mpsc::Sender;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::*;

/// Windows turns whatever the output has into this.
pub(crate) const RATE: u32 = 48_000;
const CHANNELS: u16 = 2;
/// Numbers with a point. Its name lies in a part of the bindings that nothing else needs.
const FLOATS: u16 = 3;
/// What Windows holds for us, in steps of 100 ns. We come far more often.
const HELD: i64 = 2_000_000;

#[implement(IMMNotificationClient)]
struct Changes(Sender<Todo>);
impl IMMNotificationClient_Impl for Changes_Impl {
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

/// A program begins to play for the first time.
#[implement(IAudioSessionNotification)]
struct Newcomers(Sender<Todo>);
impl IAudioSessionNotification_Impl for Newcomers_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Result<()> {
        let _ = self.0.send(Todo::Players);
        Ok(())
    }
}

/// One that was silent goes on.
#[implement(IAudioSessionEvents)]
struct Begins(Sender<Todo>);
impl IAudioSessionEvents_Impl for Begins_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnStateChanged(&self, new: AudioSessionState) -> Result<()> {
        if new == AudioSessionStateActive {
            let _ = self.0.send(Todo::Players);
        }
        Ok(())
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> {
        Ok(())
    }
}

/// All outputs of this computer. Windows says when another one is in use, for as long as this lives.
pub(crate) struct Outputs {
    all: IMMDeviceEnumerator,
    changes: IMMNotificationClient,
    own: Sender<Todo>,
}

impl Outputs {
    pub(crate) fn new(own: Sender<Todo>) -> Result<Outputs> {
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let changes = IMMNotificationClient::from(Changes(own.clone()));
            all.RegisterEndpointNotificationCallback(&changes)?;
            Ok(Outputs { all, changes, own })
        }
    }

    /// The one in use.
    pub(crate) fn find(&self) -> Result<Output> {
        unsafe {
            let device = self.all.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let players: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let meter = device.Activate(CLSCTX_ALL, None)?;
            // Windows only tells about new ones after somebody has asked for those that there are.
            let known = Players::listen(&players, &self.own)?;
            let newcomers = IAudioSessionNotification::from(Newcomers(self.own.clone()));
            players.RegisterSessionNotification(&newcomers)?;
            Ok(Output { device, players, newcomers, meter, known, own: self.own.clone() })
        }
    }
}

impl Drop for Outputs {
    fn drop(&mut self) {
        let _ = unsafe { self.all.UnregisterEndpointNotificationCallback(&self.changes) };
    }
}

/// The programs that have played something on an output. Each says when it goes on.
struct Players(Vec<(IAudioSessionControl, IAudioSessionEvents)>);

impl Players {
    fn listen(all: &IAudioSessionManager2, own: &Sender<Todo>) -> Result<Players> {
        let mut out = Players(vec![]);
        unsafe {
            let list = all.GetSessionEnumerator()?;
            for i in 0..list.GetCount()? {
                let Ok(one) = list.GetSession(i) else { continue };
                if one.GetState().is_ok_and(|s| s != AudioSessionStateExpired) {
                    let begins = IAudioSessionEvents::from(Begins(own.clone()));
                    one.RegisterAudioSessionNotification(&begins)?;
                    out.0.push((one, begins));
                }
            }
        }
        Ok(out)
    }
}

impl Drop for Players {
    fn drop(&mut self) {
        for (one, begins) in &self.0 {
            let _ = unsafe { one.UnregisterAudioSessionNotification(begins) };
        }
    }
}

pub(crate) struct Output {
    device: IMMDevice,
    players: IAudioSessionManager2,
    newcomers: IAudioSessionNotification,
    meter: IAudioMeterInformation,
    known: Players,
    own: Sender<Todo>,
}

impl Output {
    /// Look again who there is.
    pub(crate) fn meet(&mut self) -> Result<()> {
        self.known = Players::listen(&self.players, &self.own)?;
        Ok(())
    }
    /// A program has begun to play and not ended. Some play silence for hours.
    pub(crate) fn busy(&self) -> bool {
        let plays = |s: &IAudioSessionControl| unsafe { s.GetState() } == Ok(AudioSessionStateActive);
        self.known.0.iter().any(|(s, _)| plays(s))
    }
    /// How loud the loudest is now, as the programs play it. Windows measures that anyway.
    pub(crate) fn peak(&self) -> Result<f32> {
        unsafe { self.meter.GetPeakValue() }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        let _ = unsafe { self.players.UnregisterSessionNotification(&self.newcomers) };
    }
}

fn format() -> WAVEFORMATEX {
    let size = CHANNELS * 4;
    WAVEFORMATEX {
        wFormatTag: FLOATS,
        nChannels: CHANNELS,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * size as u32,
        nBlockAlign: size,
        wBitsPerSample: 32,
        cbSize: 0,
    }
}

/// The sound that goes to an output, for as long as this lives.
pub(crate) struct Capture {
    client: IAudioClient,
    line: IAudioCaptureClient,
}

impl Capture {
    pub(crate) fn begin(of: &Output) -> Result<Capture> {
        let how = AUDCLNT_STREAMFLAGS_LOOPBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        unsafe {
            let client: IAudioClient = of.device.Activate(CLSCTX_ALL, None)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, HELD, 0, &format(), None)?;
            let line = client.GetService()?;
            client.Start()?;
            Ok(Capture { client, line })
        }
    }

    /// Give `to` all that has come since the last time, both sides as one. Returns how many values that were.
    pub(crate) fn read(&self, to: &mut dyn FnMut(&mut dyn Iterator<Item = f32>)) -> Result<usize> {
        let mut all = 0;
        unsafe {
            while self.line.GetNextPacketSize()? > 0 {
                let (mut data, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.line.GetBuffer(&mut data, &mut n, &mut flags, None, None)?;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    to(&mut std::iter::repeat_n(0.0, n as usize));
                } else {
                    // SAFETY: Windows gives this many values in the format above, until they are given back below.
                    let both =
                        std::slice::from_raw_parts(data as *const [f32; CHANNELS as usize], n as usize);
                    to(&mut both.iter().map(|b| (b[0] + b[1]) / 2.0));
                }
                self.line.ReleaseBuffer(n)?;
                all += n as usize;
            }
        }
        Ok(all)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // While it runs, Windows keeps the computer awake for it.
        let _ = unsafe { self.client.Stop() };
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Play a tone on the output in use, for as long as this lasts.
    pub(crate) fn play(hz: f32, loud: f32, long: Duration) {
        let begin = Instant::now();
        let mut n = 0;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let device = all.GetDefaultAudioEndpoint(eRender, eMultimedia).unwrap();
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).unwrap();
            let how = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, HELD, 0, &format(), None).unwrap();
            let line: IAudioRenderClient = client.GetService().unwrap();
            let room = client.GetBufferSize().unwrap();
            client.Start().unwrap();
            while begin.elapsed() < long {
                let free = room - client.GetCurrentPadding().unwrap();
                let to = line.GetBuffer(free).unwrap() as *mut [f32; 2];
                for i in 0..free as usize {
                    let v = (std::f32::consts::TAU * hz * (n + i) as f32 / RATE as f32).sin() * loud;
                    to.add(i).write([v; 2]);
                }
                line.ReleaseBuffer(free, 0).unwrap();
                n += free as usize;
                std::thread::sleep(Duration::from_millis(50));
            }
            client.Stop().unwrap();
        }
    }
}
