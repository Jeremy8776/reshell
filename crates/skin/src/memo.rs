//! What is worked out once for an answer of a source and kept with it, because a folder can have thousands of files and
//! a panel asks for this with every picture: what tells its entries apart, and which of them fit some letters.
use crate::feed::Answer;
use crate::folder_view::letters;
use crate::session::entry_ids;
use crate::value::Val;
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

#[derive(Clone, Debug, Default)]
pub struct Memo {
    ids: OnceCell<Rc<[String]>>,
    /// For the letters that were typed last.
    found: RefCell<Option<(String, Rc<[usize]>)>>,
}

/// It follows from the rest of the answer, so it makes no two of them differ.
impl PartialEq for Memo {
    fn eq(&self, _: &Memo) -> bool {
        true
    }
}

impl Answer {
    /// What tells the entries apart, in their order. See [`entry_ids`].
    pub fn ids(&self) -> &Rc<[String]> {
        self.memo.ids.get_or_init(|| entry_ids(&self.list).into())
    }

    /// The entries that fit these letters, the best first. `None`: all of them do, as they stand.
    pub fn found(&self, typed: &str) -> Option<Rc<[usize]>> {
        let typed = &letters(typed)[..];
        // The source can know it better: it gives them in the order that somebody wants.
        if typed.is_empty() || typed == self.sought {
            return None;
        }
        let mut found = self.memo.found.borrow_mut();
        if let Some((t, all)) = &*found
            && t == typed
        {
            return Some(all.clone());
        }
        let names = self.list.iter().map(|r| ["name", "app", "text", "title"].iter().find_map(|n| r.get(*n)));
        let names = names.map(|n| if let Some(Val::Text(t)) = n { &t[..] } else { "" });
        let all: Rc<[usize]> = crate::find::ranked(names, typed).into();
        *found = Some((typed.into(), all.clone()));
        Some(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Record;

    #[test]
    fn it_is_worked_out_once_and_changes_nothing() {
        let one = |n: &str| {
            Record::from([("id".into(), Val::Text(n.into())), ("name".into(), Val::Text(n.into()))])
        };
        let a = Answer { list: ["b", "ab", "a"].map(one).into(), ..Default::default() };
        let b = a.clone();
        assert_eq!(a.ids()[..], ["b", "ab", "a"]);
        assert!(Rc::ptr_eq(a.ids(), a.ids()) && a == b);
        assert_eq!(a.found(" "), None);
        let first = a.found("a").unwrap();
        assert_eq!(first[..], [1, 2]);
        assert!(Rc::ptr_eq(&first, &a.found("a ").unwrap()));
        assert_eq!(a.found("b").unwrap()[..], [0, 1]);
        let known = Answer { sought: "b".into(), ..a.clone() };
        assert_eq!(
            (known.found(" b"), known.found("a").is_some()),
            (None, true),
            "the source has looked already"
        );
    }
}
