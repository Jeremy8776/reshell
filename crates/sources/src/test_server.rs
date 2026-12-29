//! A server on this computer that says what a test wants, however wrong, and keeps what it was asked.
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Seen {
    asked: Vec<String>,
    connections: usize,
    now: usize,
    most: usize,
}

pub struct Server {
    /// `http://localhost:` and its port.
    pub at: String,
    pub port: u16,
    seen: Arc<Mutex<Seen>>,
}

pub fn ok(body: &str) -> Vec<u8> {
    format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len()).into()
}
pub fn says(status: &str, headers: &str) -> Vec<u8> {
    format!("HTTP/1.1 {status}\r\n{headers}Content-Length: 0\r\n\r\n").into()
}

/// Whether the question is there, with its form when it has one.
fn whole(got: &[u8]) -> bool {
    let Some(end) = got.windows(4).position(|w| w == b"\r\n\r\n") else { return false };
    let head = String::from_utf8_lossy(&got[..end]).to_ascii_lowercase();
    let long = head.split("content-length:").nth(1).and_then(|l| l.lines().next()?.trim().parse().ok());
    got.len() >= end + 4 + long.unwrap_or(0)
}

impl Server {
    /// `answer` gets the whole question, and the stream for whoever wants to write to it in an odd way.
    pub fn new(answer: impl Fn(&str, &mut TcpStream) -> Vec<u8> + Send + Sync + 'static) -> Server {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Seen::default()));
        let (all, answer) = (seen.clone(), Arc::new(answer));
        std::thread::spawn(move || {
            for mut c in l.incoming().map_while(Result::ok) {
                all.lock().unwrap().connections += 1;
                let (all, answer) = (all.clone(), answer.clone());
                std::thread::spawn(move || {
                    let (mut got, mut b) = (vec![], [0; 4096]);
                    while !whole(&got) {
                        match c.read(&mut b) {
                            Ok(n) if n > 0 => got.extend_from_slice(&b[..n]),
                            _ => return,
                        }
                    }
                    let question = String::from_utf8_lossy(&got).into_owned();
                    {
                        let mut s = all.lock().unwrap();
                        s.asked.push(question.clone());
                        s.now += 1;
                        s.most = s.most.max(s.now);
                    }
                    let out = answer(&question, &mut c);
                    all.lock().unwrap().now -= 1;
                    let _ = c.write_all(&out);
                });
            }
        });
        Server { at: format!("http://localhost:{port}"), port, seen }
    }
    pub fn asked(&self) -> Vec<String> {
        self.seen.lock().unwrap().asked.clone()
    }
    pub fn connections(&self) -> usize {
        self.seen.lock().unwrap().connections
    }
    pub fn most_at_once(&self) -> usize {
        self.seen.lock().unwrap().most
    }
}
