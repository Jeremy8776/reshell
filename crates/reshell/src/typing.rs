//! Typing in a text field. The window that takes the mouse gets the keyboard for as long as it lasts, as
//! any window with a text box does. No hook: keys only come here while someone types here.
use crate::app::App;
use windows::core::Result;

impl App {
    /// Start typing in this field.
    pub fn type_in(&mut self, _key: &str) {}
    /// Put this text in a field, as if it had been typed.
    pub fn write(&mut self, _key: &str, _text: &str) {}
    /// The mouse marks text.
    pub fn select(&mut self, _x: i32, _y: i32) -> Result<()> {
        Ok(())
    }
}
