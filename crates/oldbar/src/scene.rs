//! The picture a skin makes of the current state: elements with a place, content, a name and an
//! action. Drawing, clicking and screen readers all use this one record, so they cannot disagree.
use crate::time::LocalTime;
use smooth_shapes::{Rect, color::Color};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub used: u64,
    pub total: u64,
}

impl Memory {
    pub fn percent(&self) -> u8 {
        (self.used as f64 * 100.0 / self.total.max(1) as f64).round().clamp(0.0, 100.0) as u8
    }
}

/// Values a skin can show. Load is whole per cent: smaller changes are not worth a repaint.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Data {
    pub cpu: Option<u8>,
    pub memory: Option<Memory>,
    pub time: LocalTime,
}

/// An open window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub id: u64,
    pub title: String,
    pub minimised: bool,
    /// Changes whenever there is a new icon; `None` while there is none yet.
    pub icon: Option<u32>,
}

pub struct World<'a> {
    pub data: &'a Data,
    pub apps: &'a [App],
    pub active: Option<u64>,
}

pub trait Measure {
    /// Width and height of one line of text.
    fn line(&self, text: &str, size: f32, weight: u16) -> (f32, f32);
}

/// Names an element across scenes: the same key means the same thing on screen.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Item(String),
    App(u64),
    /// Stands for the apps that did not fit.
    More,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Bring a window to the front, or minimise it if it is there already.
    ToggleApp(u64),
}

/// One thing to paint. Places are relative to the element.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text {
        text: String,
        rect: Rect,
        size: f32,
        weight: u16,
        color: Color,
        align: crate::Align,
    },
    Fill {
        rect: Rect,
        radius: f32,
        color: Color,
    },
    /// `value` is 0 to 1.
    Ring {
        rect: Rect,
        width: f32,
        value: f32,
        color: Color,
        track: Color,
    },
    Icon {
        app: u64,
        version: u32,
        rect: Rect,
        opacity: f32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub key: Key,
    /// Within the usable part of the screen.
    pub rect: Rect,
    pub parts: Vec<Part>,
    pub action: Option<Action>,
    /// What a screen reader says.
    pub name: String,
}

impl Element {
    /// False when moving is enough and nothing has to be painted.
    pub fn needs_paint(&self, before: &Element) -> bool {
        (self.rect.w, self.rect.h) != (before.rect.w, before.rect.h) || self.parts != before.parts
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub panel: Rect,
    pub elements: Vec<Element>,
    /// The window that has the focus, if it has a button.
    pub active: Option<Key>,
}

impl Scene {
    pub fn find(&self, key: &Key) -> Option<&Element> {
        self.elements.iter().find(|e| e.key == *key)
    }
    /// The clickable element at a point.
    pub fn hit(&self, x: f32, y: f32) -> Option<&Element> {
        self.panel
            .contains(x, y)
            .then(|| self.elements.iter().rev().find(|e| e.action.is_some() && e.rect.contains(x, y)))
            .flatten()
    }
}
