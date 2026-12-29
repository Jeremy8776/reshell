//! Which notifications are new to the person. The number on a button counts these only, as chat programs do.
//!
//! Windows keeps a notification until somebody dismisses it, so most of what it has is old. One is new when it came after its
//! program was last in front. Those from before Reshell started are old: nobody can say whether they were seen.
//!
//! Invariants:
//! - Nothing is dismissed here. Windows' notification centre and the lists of skins still have all of them.
//! - The time is that of Windows' own clock, for the notifications and for the programs.
use std::collections::HashMap;

pub struct Unread {
    since: i64,
    /// When each program was last in front, by what Windows calls it, in small letters.
    seen: HashMap<String, i64>,
}

impl Unread {
    pub fn new(now: i64) -> Unread {
        Unread { since: now, seen: HashMap::new() }
    }

    pub fn since(&self) -> i64 {
        self.since
    }

    /// This program is in front, or was until now.
    pub fn see(&mut self, program: &str, now: i64) {
        self.seen.insert(program.to_lowercase(), now);
    }

    /// Whether the person has not been at the program since this came.
    pub fn is_new(&self, program: &str, came: i64) -> bool {
        came > self.since && self.seen.get(&program.to_lowercase()).is_none_or(|s| came > *s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_came_since_the_program_was_in_front_is_new() {
        let mut u = Unread::new(100);
        assert!(!u.is_new("Chat", 50) && !u.is_new("Chat", 100), "from before the start");
        assert!(u.is_new("Chat", 110));
        u.see("CHAT", 120);
        assert!(!u.is_new("Chat", 110) && !u.is_new("chat", 120));
        assert!(u.is_new("Chat", 130), "it came after that");
        assert!(u.is_new("Mail", 110), "each program has its own");
    }
}
