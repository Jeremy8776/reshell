//! A right that only one program of this session can have at a time.
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

/// Free again when it is dropped, and when the program ends in any way.
#[derive(Debug)]
pub struct Claim(HANDLE);

// Only its being there counts, and any thread may close it.
unsafe impl Send for Claim {}

impl Claim {
    /// `None` while someone else has the right with this name.
    pub fn new(name: &str) -> Option<Claim> {
        unsafe {
            let made = Claim(CreateMutexW(None, false, &HSTRING::from(format!("Local\\{name}"))).ok()?);
            (GetLastError() != ERROR_ALREADY_EXISTS).then_some(made)
        }
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_at_a_time() {
        let name = format!("Reshell.Test.{}", std::process::id());
        let first = Claim::new(&name);
        assert!(first.is_some() && Claim::new(&name).is_none());
        drop(first);
        assert!(Claim::new(&name).is_some());
    }
}
