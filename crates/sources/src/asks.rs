//! A door for programs, scripts and assistants that want an answer from the person: one of them asks through a pipe with a name, and the
//! word on the button that was pressed goes back the same way.
//!
//! Invariants:
//! - Only programs of the same person on this computer get through, in both directions: the asker makes sure that nobody else
//!   has opened the door in our place, because what comes out of it can be a permission.
//! - A question ends with whoever asks it. When Reshell ends, the asker gets no answer.
//! - Without an answer of the person there is none. Nothing here makes one up.
use crate::ask_wire::Question;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::*;
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Pipes::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{HSTRING, PWSTR, Result};

/// Questions at the same time, from all programs.
const MOST: u32 = 20;
const LONGEST: usize = 64 * 1024;
/// How often to see whether the asker is still there.
const EVERY: Duration = Duration::from_millis(200);
/// How long one may take to say what it wants.
const PATIENCE: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub enum AskNews {
    /// Questions are numbered.
    Came(u64, Question, Reply),
    /// Whoever asked this is gone.
    Gone(u64),
}

/// The way back. Let go of it to say that nobody answers.
#[derive(Debug)]
pub struct Reply(Sender<String>);

impl Reply {
    pub fn give(self, word: String) {
        let _ = self.0.send(word);
    }
    /// For tests: what comes out goes nowhere.
    pub fn nowhere() -> Reply {
        Reply(channel().0)
    }
}

type Tell = Arc<dyn Fn(AskNews) + Send + Sync>;

pub struct Asks(Option<(String, Tell)>);

impl Asks {
    /// `name` tells the door from others on this computer.
    pub fn new(name: String, tell: impl Fn(AskNews) + Send + Sync + 'static) -> Asks {
        Asks(Some((name, Arc::new(tell))))
    }
    /// It stays open from now on.
    pub fn open(&mut self) {
        if let Some((name, tell)) = self.0.take() {
            let _ = std::thread::Builder::new().name("asks".into()).spawn(move || listen(&name, tell));
        }
    }
}

struct Pipe(HANDLE);
unsafe impl Send for Pipe {}
impl Drop for Pipe {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn place(name: &str) -> HSTRING {
    HSTRING::from(format!(r"\\.\pipe\{name}"))
}

/// The person that this program runs for, as Windows writes it.
fn person() -> Result<Vec<u8>> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let token = Pipe(token);
        let mut size = 0;
        let _ = GetTokenInformation(token.0, TokenUser, None, 0, &mut size);
        let mut all = vec![0u8; size as usize];
        GetTokenInformation(token.0, TokenUser, Some(all.as_mut_ptr() as _), size, &mut size)?;
        let sid = (all.as_ptr() as *const TOKEN_USER).read_unaligned().User.Sid;
        Ok(std::slice::from_raw_parts(sid.0 as *const u8, GetLengthSid(sid) as usize).to_vec())
    }
}

/// It belongs to this person, and nobody else may touch it.
struct Ours(PSECURITY_DESCRIPTOR);
impl Ours {
    fn new() -> Result<Ours> {
        let sid = person()?;
        unsafe {
            let mut text = PWSTR::null();
            ConvertSidToStringSidW(PSID(sid.as_ptr() as _), &mut text)?;
            let written = text.to_string().unwrap_or_default();
            LocalFree(Some(HLOCAL(text.0 as _)));
            let (rule, mut made) =
                (format!("O:{written}D:P(A;;GA;;;{written})"), PSECURITY_DESCRIPTOR::default());
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(rule),
                SDDL_REVISION_1,
                &mut made,
                None,
            )?;
            Ok(Ours(made))
        }
    }
}
impl Drop for Ours {
    fn drop(&mut self) {
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

fn listen(name: &str, tell: Tell) {
    let Ok(ours) = Ours::new() else { return };
    let number = Arc::new(AtomicU64::new(1));
    let mut first = FILE_FLAG_FIRST_PIPE_INSTANCE;
    loop {
        let rule = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: ours.0.0,
            bInheritHandle: false.into(),
        };
        let kind = PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
        let size = LONGEST as u32;
        let p = unsafe {
            CreateNamedPipeW(&place(name), PIPE_ACCESS_DUPLEX | first, kind, MOST, size, size, 0, Some(&rule))
        };
        if p.is_invalid() {
            // As many as there may be, or an earlier Reshell is just ending.
            std::thread::sleep(PATIENCE);
            continue;
        }
        let p = Pipe(p);
        first = FILE_FLAGS_AND_ATTRIBUTES(0);
        let came = unsafe { ConnectNamedPipe(p.0, None) };
        if came.is_err_and(|e| e.code() != ERROR_PIPE_CONNECTED.to_hresult()) {
            continue;
        }
        let (tell, number) = (tell.clone(), number.clone());
        let _ = std::thread::Builder::new().name("ask".into()).spawn(move || talk(&p, &tell, &number));
    }
}

/// How much there is to read. `None`: nobody is there any more.
fn waiting(p: &Pipe) -> Option<u32> {
    let mut there = 0;
    unsafe { PeekNamedPipe(p.0, None, 0, None, Some(&mut there), None) }.ok().map(|_| there)
}

fn read(p: &Pipe) -> Result<Vec<u8>> {
    let (mut all, mut got) = (vec![0; LONGEST], 0);
    unsafe { ReadFile(p.0, Some(&mut all), Some(&mut got), None)? };
    all.truncate(got as usize);
    Ok(all)
}

/// The first letter tells an answer from the reason why there is none.
fn say(p: &Pipe, answered: bool, text: &str) {
    let all = format!("{}{text}", if answered { '+' } else { '-' });
    unsafe {
        if WriteFile(p.0, Some(all.as_bytes()), None, None).is_ok() {
            // Until it has been read, or closing would lose it.
            let _ = FlushFileBuffers(p.0);
        }
    }
}

/// With one that asks, until it has its answer or is gone.
fn talk(p: &Pipe, tell: &Tell, number: &AtomicU64) {
    let begin = Instant::now();
    while waiting(p) == Some(0) && begin.elapsed() < PATIENCE {
        std::thread::sleep(Duration::from_millis(10));
    }
    if waiting(p).is_none_or(|n| n == 0) {
        return;
    }
    let q = match read(p).map_err(|_| "The question is too long".into()).and_then(|j| Question::read(&j)) {
        Ok(q) => q,
        Err(e) => return say(p, false, &e),
    };
    let (n, (tx, answer)) = (number.fetch_add(1, Relaxed), channel());
    tell(AskNews::Came(n, q, Reply(tx)));
    loop {
        match answer.recv_timeout(EVERY) {
            Ok(word) => return say(p, true, &word),
            Err(RecvTimeoutError::Disconnected) => return say(p, false, "Nobody has answered"),
            Err(RecvTimeoutError::Timeout) if waiting(p).is_none() => return tell(AskNews::Gone(n)),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

/// Ask a Reshell that is running, and wait. What comes back is the word on the button that the person has pressed.
pub fn ask(name: &str, json: &[u8]) -> std::result::Result<String, String> {
    Question::read(json)?;
    let place = place(name);
    let begin = Instant::now();
    let p = loop {
        // It learns who we are and cannot act for us.
        let how = SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;
        let access = (GENERIC_READ | GENERIC_WRITE).0;
        match unsafe { CreateFileW(&place, access, FILE_SHARE_NONE, None, OPEN_EXISTING, how, None) } {
            Ok(p) => break Pipe(p),
            Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() && begin.elapsed() < PATIENCE => {
                let _ = unsafe { WaitNamedPipeW(&place, 200) };
            }
            Err(_) => return Err("Reshell is not running, or no skin that is on shows questions".into()),
        }
    };
    if !belongs_to_us(&p) {
        return Err("Somebody else answers in the place of Reshell".into());
    }
    let lost = |_| "Reshell has ended".to_string();
    let mode = PIPE_READMODE_MESSAGE;
    unsafe {
        SetNamedPipeHandleState(p.0, Some(&mode), None, None).map_err(lost)?;
        WriteFile(p.0, Some(json), None, None).map_err(lost)?;
    }
    let said = String::from_utf8(read(&p).map_err(lost)?).unwrap_or_default();
    match said.split_at_checked(1) {
        Some(("+", word)) => Ok(word.into()),
        Some((_, why)) => Err(why.into()),
        None => Err("Nobody has answered".into()),
    }
}

fn belongs_to_us(p: &Pipe) -> bool {
    let (mut owner, mut all) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
    unsafe {
        let info = OWNER_SECURITY_INFORMATION;
        let got =
            GetSecurityInfo(p.0, SE_KERNEL_OBJECT, info, Some(&mut owner), None, None, None, Some(&mut all));
        let ours =
            got == ERROR_SUCCESS && person().is_ok_and(|s| EqualSid(owner, PSID(s.as_ptr() as _)).is_ok());
        LocalFree(Some(HLOCAL(all.0)));
        ours
    }
}

/// The door of whoever runs in this session of Windows.
pub fn door(name: &str) -> String {
    let mut session = 0;
    let _ = unsafe {
        windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(std::process::id(), &mut session)
    };
    format!("{name}.{session}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Receiver;

    const YES_NO: &str = r#"{"title":"Go on?","buttons":["Yes","No é"]}"#;

    fn open(test: &str) -> (String, Receiver<AskNews>) {
        let name = door(&format!("Reshell.Test.{test}.{}", std::process::id()));
        let (tx, news) = channel();
        Asks::new(name.clone(), move |n| drop(tx.send(n))).open();
        // The door opens on a thread of its own.
        let begin = Instant::now();
        while unsafe { WaitNamedPipeW(&place(&name), 50) }.0 == 0 && begin.elapsed() < PATIENCE {
            std::thread::sleep(Duration::from_millis(5));
        }
        (name, news)
    }
    fn came(news: &Receiver<AskNews>) -> (u64, Question, Reply) {
        match news.recv_timeout(Duration::from_secs(5)) {
            Ok(AskNews::Came(n, q, r)) => (n, q, r),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn each_gets_its_own_answer() {
        let (name, news) = open("answers");
        let asker = |name: String| std::thread::spawn(move || ask(&name, YES_NO.as_bytes()));
        let one = asker(name.clone());
        let (a, q, to_one) = came(&news);
        let two = asker(name.clone());
        let (b, _, to_two) = came(&news);
        assert!(q.title == "Go on?" && a != b);
        to_two.give("No é".into());
        assert_eq!(two.join().unwrap(), Ok("No é".into()));
        // The first still waits. Letting go of it is no answer.
        assert!(!one.is_finished());
        drop(to_one);
        assert_eq!(one.join().unwrap(), Err("Nobody has answered".into()));
        // What is wrong with a question is said without asking anybody.
        assert!(ask(&name, b"{}").unwrap_err().contains("title"));
        assert!(news.try_recv().is_err());
    }

    #[test]
    fn a_question_ends_with_whoever_asks() {
        let (name, news) = open("ends");
        let access = (GENERIC_READ | GENERIC_WRITE).0;
        let flags = FILE_FLAGS_AND_ATTRIBUTES(0);
        let p =
            unsafe { CreateFileW(&place(&name), access, FILE_SHARE_NONE, None, OPEN_EXISTING, flags, None) };
        let p = Pipe(p.unwrap());
        unsafe { WriteFile(p.0, Some(YES_NO.as_bytes()), None, None) }.unwrap();
        let (n, _, reply) = came(&news);
        assert!(belongs_to_us(&p) && news.recv_timeout(EVERY * 3).is_err(), "it waits");
        drop(p);
        assert!(matches!(news.recv_timeout(Duration::from_secs(5)), Ok(AskNews::Gone(g)) if g == n));
        reply.give("too late".into());
    }

    #[test]
    fn without_reshell_there_is_no_answer() {
        assert!(ask("Reshell.Test.Nobody", YES_NO.as_bytes()).unwrap_err().contains("not running"));
    }
}
