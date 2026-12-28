//! A second process that gives the taskbar and the icons on the desktop back when the first one is gone.
//!
//! It waits on a pipe that only the first process holds open. Windows closes it however that process
//! ends, so there is nothing to poll and no process number that could be mistaken for another.
//!
//! The guard is not a child of the first process: a process in between starts it and ends at once.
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
const PATIENCE: Duration = Duration::from_secs(600);

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;

/// Keeps the guard waiting. When this is dropped, the guard finishes its work and ends.
pub struct Guard {
    /// The process that has started the guard. Its pipe is the one that counts.
    _first: Child,
    id: u32,
    started: Instant,
}

impl Guard {
    /// Returns once the guard is waiting. `gone` is called when it ends, from another thread.
    /// `command` has to run [`step_out`], or [`wait_and_give_back`] itself.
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
            let _ = out.read_line(&mut line);
            let id = line.trim().strip_prefix(READY).and_then(|n| n.trim().parse::<u32>().ok());
            if tx.send(id).is_ok() && id.is_some() {
                // Nothing more is ever written, so this returns when the guard ends.
                let _ = out.read(&mut [0]);
                gone();
            }
        };
        let listening = std::thread::Builder::new().name("guard".into()).spawn(listen);
        if listening.is_ok()
            && let Ok(Some(id)) = rx.recv_timeout(START)
        {
            return Ok(Guard { _first: child, id, started: Instant::now() });
        }
        let _ = child.kill();
        Err("The guard did not report that it is waiting".into())
    }

    pub fn id(&self) -> u32 {
        self.id
    }
    pub fn age(&self) -> Duration {
        self.started.elapsed()
    }
}

/// The first step of a guard: start the one that does the work, which `command` has to be, and end. So the guard has
/// no parent any more, and whoever ends Reshell with all processes below it does not find the guard.
/// It gets the pipes that Reshell gave to this process.
pub fn step_out(mut command: Command) -> Result<(), String> {
    command.stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::null());
    let started = command.creation_flags(CREATE_NO_WINDOW).spawn();
    started.map(|_| ()).map_err(|e| format!("The guard cannot be started: {e}"))
}

/// The work of the guard. `give_back` says whether there was something to give back. `claim` gives `None` while another Reshell is running: that one has read the
/// notes and looks after everything now. Between two tries the claim is free, so that a new Reshell can start.
pub fn wait_and_give_back<T>(
    give_back: impl Fn() -> Result<bool, String>,
    claim: impl Fn() -> Option<T>,
) -> Result<bool, String> {
    println!("{READY} {}", std::process::id());
    let _ = std::io::stdin().read_to_end(&mut vec![]);
    let ended = Instant::now();
    loop {
        let done = match claim() {
            // Held until this try is over.
            Some(_claimed) => match give_back() {
                Err(e) => Err(e),
                done => return done,
            },
            None if ended.elapsed() > ENDING => return Ok(false),
            None => {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
        };
        if ended.elapsed() > PATIENCE {
            return done;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
