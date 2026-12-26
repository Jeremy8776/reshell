//! A second process that gives the taskbar back when the first one is gone.
//!
//! It waits on a pipe that only the first process holds open. Windows closes it however that process
//! ends, so there is nothing to poll and no process number that could be mistaken for another.
use crate::{Note, Taskbar, give_back};
use std::io::{BufRead, BufReader, Read};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

const READY: &str = "waiting";
/// A virus scanner may look at a new process first.
const START: Duration = Duration::from_secs(10);
/// How long the name of a program that has just ended may still be taken.
const ENDING: Duration = Duration::from_secs(2);
/// Explorer may be restarting, or be slow to come back.
const PATIENCE: Duration = Duration::from_secs(120);

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;

/// Keeps the guard waiting. When this is dropped, the guard finishes its work and ends.
pub struct Guard {
    child: Child,
    started: Instant,
}

impl Guard {
    /// Returns once the guard is waiting. `gone` is called when it ends, from another thread.
    /// `command` has to run [`wait_and_give_back`].
    pub fn start(
        mut command: impl FnMut() -> Command,
        gone: impl FnOnce() + Send + 'static,
    ) -> Result<Guard, String> {
        let mut spawn = |flags| {
            let mut c = command();
            c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(flags).spawn()
        };
        // Without a console, so closing the terminal does not end it. Outside the job as well, so the
        // program that started us cannot take both along, where that program allows it.
        let mut child = spawn(CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB)
            .or_else(|_| spawn(CREATE_NO_WINDOW))
            .map_err(|e| format!("The guard cannot be started: {e}"))?;
        let out = child.stdout.take().ok_or("The guard has no output")?;
        let (tx, rx) = channel();
        let listen = move || {
            let mut out = BufReader::new(out);
            let mut line = String::new();
            let ready = out.read_line(&mut line).is_ok() && line.trim() == READY;
            if tx.send(ready).is_ok() && ready {
                // Nothing more is ever written, so this returns when the guard ends.
                let _ = out.read(&mut [0]);
                gone();
            }
        };
        let listening = std::thread::Builder::new().name("guard".into()).spawn(listen);
        if listening.is_ok() && rx.recv_timeout(START) == Ok(true) {
            return Ok(Guard { child, started: Instant::now() });
        }
        let _ = child.kill();
        Err("The guard did not report that it is waiting".into())
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }
    pub fn age(&self) -> Duration {
        self.started.elapsed()
    }
}

/// The work of the guard. `claim` gives `None` while another Reshell is running: that one has read the
/// note and looks after the taskbar now. The claim is held until the taskbar is back.
pub fn wait_and_give_back<T>(
    bar: &impl Taskbar,
    note: &Note,
    claim: impl Fn() -> Option<T>,
) -> Result<bool, String> {
    println!("{READY}");
    let _ = std::io::stdin().read_to_end(&mut vec![]);
    let ended = Instant::now();
    let _claimed = loop {
        match claim() {
            Some(c) => break c,
            None if ended.elapsed() > ENDING => return Ok(false),
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    loop {
        match give_back(bar, note) {
            Err(_) if ended.elapsed() < PATIENCE => std::thread::sleep(Duration::from_millis(500)),
            done => return done,
        }
    }
}
