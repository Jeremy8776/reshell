//! The clipboard history of Windows, and the thread that asks for it.
//!
//! Windows answers only a thread with an apartment of its own (`0x8000001D` everywhere else), and says that something is new only
//! to one that takes its messages. So this one waits for messages and for a bell, and does nothing until one of them comes.
//! It takes messages while it waits for an answer as well: what it has put back is fetched from it with one, and until then no
//! program gets to the clipboard.
use super::{Board, Clip, ClipNews, Found, LARGEST, MAY, Memory, NEVER, Shrink, Todo};
use crate::{Answer, Tell};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};
use windows::ApplicationModel::DataTransfer::{
    Clipboard, ClipboardHistoryItem, ClipboardHistoryItemsResultStatus as Status, DataPackageView,
    StandardDataFormats,
};
use windows::Foundation::EventHandler;
use windows::Storage::Streams::{DataReader, IRandomAccessStream};
use windows::Win32::Foundation::{CloseHandle, E_ABORT, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, Result, RuntimeType};
use windows_future::{AsyncOperationCompletedHandler, IAsyncOperation};

/// For one answer, which comes from another program.
const LONGEST: Duration = Duration::from_secs(2);

struct Windows;

fn forms(v: &DataPackageView) -> Result<Vec<String>> {
    Ok(v.AvailableFormats()?.into_iter().map(|f| f.to_string()).collect())
}

fn number(v: &DataPackageView, form: &str) -> Result<u32> {
    let s: IRandomAccessStream = wait(v.GetDataAsync(&form.into()))?.cast()?;
    let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
    wait::<u32>(r.LoadAsync(4).and_then(|l| l.cast()))?;
    let mut four = [0; 4];
    r.ReadBytes(&mut four)?;
    Ok(u32::from_le_bytes(four))
}

fn text(v: &DataPackageView) -> Result<String> {
    if !v.Contains(&StandardDataFormats::Text()?)? {
        return Ok(String::new());
    }
    Ok(wait(v.GetTextAsync())?.to_string())
}

fn picture(v: &DataPackageView) -> Result<Option<Vec<u8>>> {
    if !v.Contains(&StandardDataFormats::Bitmap()?)? {
        return Ok(None);
    }
    let s = wait(wait(v.GetBitmapAsync())?.OpenReadAsync())?;
    let long = s.Size()?;
    if long > LARGEST {
        return Ok(None);
    }
    let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
    let there: u32 = wait(r.LoadAsync(long as u32).and_then(|l| l.cast()))?;
    let mut bytes = vec![0; there as usize];
    r.ReadBytes(&mut bytes)?;
    Ok(Some(bytes))
}

impl Board for Windows {
    type Item = ClipboardHistoryItem;
    fn all(&self) -> Answer<Vec<Found<ClipboardHistoryItem>>> {
        let trouble = |e: windows::core::Error| {
            format!("Windows does not say what is in the clipboard history (error {:#x})", e.code().0)
        };
        let got = wait(Clipboard::GetHistoryItemsAsync()).map_err(trouble)?;
        match got.Status().map_err(trouble)? {
            Status::Success => {}
            Status::ClipboardHistoryDisabled => {
                let place = "Windows Settings, System, Clipboard";
                return Err(format!(
                    "The clipboard history of Windows is switched off. You can change that in {place}"
                ));
            }
            _ => return Err("Windows does not let Reshell see the clipboard history".into()),
        }
        let one = |i: ClipboardHistoryItem| {
            Some(Found(i.Id().ok()?.to_string(), i.Timestamp().ok()?.UniversalTime, i))
        };
        Ok(got.Items().map_err(trouble)?.into_iter().filter_map(one).collect())
    }
    fn forms(&self, i: &ClipboardHistoryItem) -> Vec<String> {
        // Without an answer it is as good as marked.
        i.Content().and_then(|v| forms(&v)).unwrap_or_else(|_| vec![NEVER.into()])
    }
    fn may(&self, i: &ClipboardHistoryItem) -> Option<u32> {
        i.Content().and_then(|v| number(&v, MAY)).ok()
    }
    fn text(&self, i: &ClipboardHistoryItem) -> Option<String> {
        i.Content().and_then(|v| text(&v)).ok()
    }
    fn picture(&self, i: &ClipboardHistoryItem) -> Option<Vec<u8>> {
        i.Content().and_then(|v| picture(&v)).ok().flatten()
    }
    fn put_back(&self, i: &ClipboardHistoryItem) {
        let _ = Clipboard::SetHistoryItemAsContent(i);
        // It has to stay when Reshell ends.
        let _ = Clipboard::Flush();
    }
    fn remove(&self, i: &ClipboardHistoryItem) {
        let _ = Clipboard::DeleteItemFromHistory(i);
    }
    fn clear(&self) {
        let _ = Clipboard::ClearHistory();
    }
}

/// Wakes the thread.
struct Bell(HANDLE);

// Handles of the system may be used from any thread.
unsafe impl Send for Bell {}
unsafe impl Sync for Bell {}

impl Bell {
    fn new() -> Result<Arc<Bell>> {
        Ok(Arc::new(Bell(unsafe { CreateEventW(None, false, false, None) }?)))
    }
    fn ring(&self) {
        let _ = unsafe { SetEvent(self.0) };
    }
}
impl Drop for Bell {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// The way to the thread, which starts with the first order.
pub(super) struct Line {
    open: Option<(Sender<Todo>, Arc<Bell>)>,
    begin: Option<(Shrink, Tell<ClipNews>)>,
}

impl Line {
    pub fn new(shrink: Shrink, tell: Tell<ClipNews>) -> Line {
        Line { open: None, begin: Some((shrink, tell)) }
    }
    pub fn started(&self) -> bool {
        self.open.is_some()
    }
    pub fn send(&mut self, what: Todo) {
        if let Some((shrink, tell)) = self.begin.take()
            && let Ok(bell) = Bell::new()
        {
            let (tx, rx) = channel();
            let own = bell.clone();
            let made =
                std::thread::Builder::new().name("clips".into()).spawn(move || work(rx, own, shrink, tell));
            self.open = made.ok().map(|_| (tx, bell));
        }
        if let Some((line, bell)) = &self.open {
            let _ = line.send(what);
            bell.ring();
        }
    }
}
impl Drop for Line {
    fn drop(&mut self) {
        // The thread hears first that nobody is there any more.
        if let Some((line, bell)) = self.open.take() {
            drop(line);
            bell.ring();
        }
    }
}

/// Rings when the history changes, for as long as it lives.
struct Ear(Option<i64>, Option<i64>);

impl Ear {
    fn new(bell: &Arc<Bell>) -> Ear {
        let (new, switched) = (bell.clone(), bell.clone());
        let new = EventHandler::new(move |_, _| {
            new.ring();
            Ok(())
        });
        let switched = EventHandler::new(move |_, _| {
            switched.ring();
            Ok(())
        });
        Ear(Clipboard::HistoryChanged(&new).ok(), Clipboard::HistoryEnabledChanged(&switched).ok())
    }
}
impl Drop for Ear {
    fn drop(&mut self) {
        let _ = self.0.map(Clipboard::RemoveHistoryChanged);
        let _ = self.1.map(Clipboard::RemoveHistoryEnabledChanged);
    }
}

/// Take the messages of Windows until the bell rings. False: it did not in this time, or waiting itself failed.
fn sleep(bell: &Bell, most: Option<Duration>) -> bool {
    let end = most.map(|m| Instant::now() + m);
    loop {
        let left = end.map_or(INFINITE, |e| e.saturating_duration_since(Instant::now()).as_millis() as u32);
        let first = unsafe { MsgWaitForMultipleObjects(Some(&[bell.0]), false, left, QS_ALLINPUT) };
        if first.0 != WAIT_OBJECT_0.0 + 1 {
            return first == WAIT_OBJECT_0;
        }
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&m) };
        }
    }
}

fn wait<T: RuntimeType + 'static>(op: Result<IAsyncOperation<T>>) -> Result<T> {
    let (op, bell) = (op?, Bell::new()?);
    let own = bell.clone();
    op.SetCompleted(&AsyncOperationCompletedHandler::new(move |_, _| {
        own.ring();
        Ok(())
    }))?;
    if !sleep(&bell, Some(LONGEST)) {
        let _ = op.Cancel();
        return Err(E_ABORT.into());
    }
    op.GetResults()
}

fn work(line: Receiver<Todo>, bell: Arc<Bell>, shrink: Shrink, tell: Tell<ClipNews>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let mut watching: Option<(Memory, Ear)> = None;
    let mut last: Option<Answer<Vec<Clip>>> = None;
    while sleep(&bell, None) {
        loop {
            match (line.try_recv(), &mut watching) {
                (Err(TryRecvError::Disconnected), _) => return,
                (Err(TryRecvError::Empty), _) => break,
                (Ok(Todo::Watch(pictures)), _) => {
                    let shrink = pictures.then_some(shrink);
                    let ear = watching.take().map_or_else(|| Ear::new(&bell), |w| w.1);
                    // Somebody new looks, and has heard nothing yet.
                    (watching, last) = (Some((Memory { all: vec![], shrink }, ear)), None);
                }
                (Ok(Todo::Rest), _) => (watching, last) = (None, None),
                // Nobody shows them, so nobody can have clicked one.
                (_, None) => {}
                (Ok(what), Some((m, _))) => {
                    if let Some(whole) = m.obey(&Windows, what) {
                        tell(ClipNews::Whole(whole));
                    }
                }
            }
        }
        let Some((m, _)) = &mut watching else { continue };
        let got = m.look(&Windows);
        if last.as_ref() != Some(&got) {
            last = Some(got.clone());
            tell(ClipNews::All(got));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::ApplicationModel::DataTransfer::DataPackage;
    use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference};

    /// As an entry of the history has it. Nothing comes near the clipboard.
    #[test]
    fn a_picture_comes_with_all_its_bytes() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let bytes: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let stream = InMemoryRandomAccessStream::new().unwrap();
        let w = DataWriter::CreateDataWriter(&stream.GetOutputStreamAt(0).unwrap()).unwrap();
        w.WriteBytes(&bytes).unwrap();
        wait::<u32>(w.StoreAsync().and_then(|s| s.cast())).unwrap();
        let p = DataPackage::new().unwrap();
        assert_eq!(picture(&p.GetView().unwrap()).unwrap(), None);
        p.SetBitmap(&RandomAccessStreamReference::CreateFromStream(&stream).unwrap()).unwrap();
        let v = p.GetView().unwrap();
        assert!(picture(&v).unwrap().unwrap() == bytes);
        assert_eq!((text(&v).unwrap(), forms(&v).unwrap()), (String::new(), vec!["Bitmap".to_string()]));
    }
}
