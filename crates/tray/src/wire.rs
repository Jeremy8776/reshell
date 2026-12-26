//! What a program says about its icon. `Shell_NotifyIcon` sends it to the window of the taskbar as a copy of
//! NOTIFYICONDATA, in which windows and pictures are 32 bits wide in every program.
//!
//! The layout was read off with a program of our own on a desktop of its own. All of it comes from other programs,
//! so nothing in it is trusted: what does not fit is no message.
use crate::Key;
use windows::Win32::UI::WindowsAndMessaging::{CopyIcon, DestroyIcon, HICON};

/// The number in front of each message.
const MARK: u32 = 0x3475_3423;
/// In front of NOTIFYICONDATA: the mark, and what it is about.
const HEAD: usize = 8;

// Bits of `uFlags`.
const MESSAGE: u32 = 1;
const ICON: u32 = 2;
const TIP: u32 = 4;
const GUID: u32 = 0x20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Add,
    Change,
    Delete,
    Version,
}

/// The number for a change. A program that adds an icon which is there already means this.
pub const CHANGE: u32 = 1;

/// A picture of ours, copied from the one of the program.
#[derive(Debug, PartialEq, Eq)]
pub struct Icon(isize);

impl Icon {
    /// `icon` is the number that the program gave.
    fn copy(icon: u32) -> Option<Icon> {
        // Such numbers are 32 bits wide, and Windows extends them with their sign.
        let h = HICON(icon as i32 as isize as _);
        unsafe { CopyIcon(h) }.ok().map(|h| Icon(h.0 as isize))
    }
    pub fn handle(&self) -> HICON {
        HICON(self.0 as _)
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        let _ = unsafe { DestroyIcon(self.handle()) };
    }
}

/// One message about an icon. What it does not mention is `None`.
#[derive(Debug, PartialEq, Eq)]
pub struct Told {
    pub key: Key,
    pub kind: Kind,
    /// The window that wants to hear about clicks.
    pub window: isize,
    pub uid: u32,
    /// The message it wants them in.
    pub message: Option<u32>,
    pub tip: Option<String>,
    pub icon: Option<Icon>,
    /// How it wants them: 0, 3 or 4.
    pub version: Option<u32>,
}

fn number(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// The words of a message about an icon.
pub fn read(b: &[u8]) -> Option<Told> {
    if number(b, 0)? != MARK {
        return None;
    }
    let kind = match number(b, 4)? {
        0 => Kind::Add,
        1 => Kind::Change,
        2 => Kind::Delete,
        4 => Kind::Version,
        _ => return None,
    };
    let of = |i: usize| number(b, HEAD + i * 4);
    let (window, uid, flags) = (of(1)? as i32 as isize, of(2)?, of(3)?);
    let has = |bit: u32| flags & bit != 0;
    let guid = b.get(HEAD + 936..HEAD + 952).filter(|_| has(GUID));
    let key = match guid.map(|g| guid_number(g.try_into().unwrap_or_default())) {
        Some(g) if g != 0 => Key::Guid(g),
        _ => Key::Window(window, uid),
    };
    let tip = b.get(HEAD + 24..HEAD + 24 + 256).filter(|_| has(TIP)).map(words);
    Some(Told {
        key,
        kind,
        window,
        uid,
        message: of(4).filter(|_| has(MESSAGE)),
        tip,
        icon: of(5).filter(|i| has(ICON) && *i != 0).and_then(Icon::copy),
        version: number(b, HEAD + 800).filter(|_| kind == Kind::Version),
    })
}

/// Whether these are the words of a program that adds an icon.
pub fn adds(b: &[u8]) -> bool {
    number(b, 0) == Some(MARK) && number(b, 4) == Some(0)
}

/// Text up to the first zero.
fn words(b: &[u8]) -> String {
    let all = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c));
    let text: Vec<u16> = all.take_while(|c| *c != 0).collect();
    String::from_utf16_lossy(&text)
}

/// The same number as in the text `{6DA68F06-00F1-4E6E-8158-7F1FFD4F9DB9}`.
fn guid_number(g: [u8; 16]) -> u128 {
    let first = u32::from_le_bytes([g[0], g[1], g[2], g[3]]) as u128;
    let (second, third) =
        (u16::from_le_bytes([g[4], g[5]]) as u128, u16::from_le_bytes([g[6], g[7]]) as u128);
    let rest = g[8..].iter().fold(0u128, |n, b| n << 8 | *b as u128);
    first << 96 | second << 80 | third << 64 | rest
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A message as `Shell_NotifyIcon` sends it.
    pub fn message(kind: u32, window: u32, uid: u32, flags: u32) -> Vec<u8> {
        let mut b = vec![0u8; 1484];
        let mut put = |at: usize, n: u32| b[at..at + 4].copy_from_slice(&n.to_le_bytes());
        put(0, MARK);
        put(4, kind);
        for (i, n) in [956, window, uid, flags, 0x8123, 0].into_iter().enumerate() {
            put(HEAD + i * 4, n);
        }
        put(HEAD + 800, 4);
        for (i, c) in "Hello tip".encode_utf16().enumerate() {
            b[HEAD + 24 + i * 2..][..2].copy_from_slice(&c.to_le_bytes());
        }
        b
    }

    #[test]
    fn a_message_says_who_and_how() {
        let t = read(&message(0, 77, 7, MESSAGE | ICON | TIP)).unwrap();
        assert_eq!((t.key, t.kind, t.window, t.uid), (Key::Window(77, 7), Kind::Add, 77, 7));
        assert_eq!((t.message, t.tip.as_deref()), (Some(0x8123), Some("Hello tip")));
        assert_eq!((t.icon, t.version), (None, None), "0 is no picture, and this is not about the version");
        assert_eq!(read(&message(4, 77, 7, 0)).unwrap().version, Some(4));
    }

    #[test]
    fn what_is_not_mentioned_does_not_count() {
        let t = read(&message(1, 77, 7, 0)).unwrap();
        assert_eq!((t.kind, t.message, t.tip), (Kind::Change, None, None));
    }

    #[test]
    fn a_name_of_its_own_comes_before_the_window() {
        let mut b = message(1, 77, 7, GUID);
        assert_eq!(read(&b).unwrap().key, Key::Window(77, 7), "an empty name is none");
        let g = [0x06, 0x8f, 0xa6, 0x6d, 0xf1, 0, 0x6e, 0x4e, 0x81, 0x58, 0x7f, 0x1f, 0xfd, 0x4f, 0x9d, 0xb9];
        b[HEAD + 936..HEAD + 952].copy_from_slice(&g);
        assert_eq!(read(&b).unwrap().key, Key::Guid(0x6DA68F06_00F1_4E6E_8158_7F1FFD4F9DB9));
    }

    #[test]
    fn nonsense_is_no_message() {
        let whole = message(0, 77, 7, MESSAGE | TIP | GUID);
        (0..whole.len()).for_each(|n| drop(read(&whole[..n])));
        assert!(read(&whole[..20]).is_none() && read(&[0; 1484]).is_none() && read(&[]).is_none());
        assert!(read(&message(9, 77, 7, 0)).is_none());
        assert!(adds(&whole) && !adds(&message(1, 77, 7, 0)) && !adds(&[]));
    }
}
