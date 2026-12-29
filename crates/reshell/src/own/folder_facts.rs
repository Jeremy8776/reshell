//! What the control panel says about opening folders in the window of a skin, in place of Windows Explorer.
use super::facts::Facts;
use crate::app::App;

/// The skin with a window for folders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opener {
    pub name: String,
    /// The person lets it see the folders. Without that it cannot show any.
    pub may: bool,
}

impl App {
    pub fn folder_opener(&self) -> Option<Opener> {
        let may = self.answers_folders();
        let d = may.or_else(|| self.could_answer_folders()).and_then(|s| self.desk_at(s))?;
        Some(Opener { name: d.live.skin().name.clone(), may: may.is_some() })
    }
}

pub fn folder_text(f: &Facts) -> String {
    const REST: &str =
        "What it cannot show, such as the Control Panel or a phone, still opens in Windows Explorer.";
    match (f.folders, &f.folder_opener) {
        (false, None) => {
            "Folders open in Windows Explorer. A skin can have a window for them, such as the skin \
                          Explorer. No skin that is on has one."
                .into()
        }
        (false, Some(o)) => format!(
            "Folders open in Windows Explorer. The window that the skin {} has for them can open in its place. Nothing \
             in Windows is changed for that, and everything is as before when Reshell ends in any way.",
            o.name
        ),
        (true, None) => {
            "No skin that is on has a window for folders, so they open in Windows Explorer. Switch one on."
                .into()
        }
        (true, Some(o)) if !o.may => format!(
            "The skin {} has a window for folders, but may not see them yet. So they open in Windows Explorer. Allow \
             it on the page of the skin.",
            o.name
        ),
        (true, Some(o)) => {
            format!("Folders open in the window that the skin {} has for them. {REST}", o.name)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::facts::tests::facts;
    use super::*;

    #[test]
    fn it_says_where_folders_open_and_what_is_missing() {
        let of = |folders, may: Option<bool>| {
            let folder_opener = may.map(|may| Opener { name: "Mine".into(), may });
            folder_text(&Facts { folders, folder_opener, ..facts(&[], None) })
        };
        assert!(of(false, None).contains("No skin that is on has one"));
        assert!(of(false, Some(true)).contains("the skin Mine has for them can"));
        assert!(of(true, None).contains("Switch one on"));
        assert!(of(true, Some(false)).contains("Allow it"));
        assert!(of(true, Some(true)).starts_with("Folders open in the window that the skin Mine has"));
    }
}
