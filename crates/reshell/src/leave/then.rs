//! What a click wanted to do when the person had not answered yet. After a yes it is done, as if the click had come only
//! then. After a no it is forgotten.
use crate::app::App;
use crate::permit::Wish;
use reshell_files::Order;
use reshell_skin::Effect;
use windows::core::Result;

pub enum Then {
    /// It is checked again from the start, so it can lead to another question, but to nothing that was not asked.
    Effect(Effect),
    /// Files that were dropped into this folder.
    Files(String, Order),
}

struct Waiting {
    desk: usize,
    wish: Wish,
    then: Then,
    cursor: (i32, i32),
}

#[derive(Default)]
pub struct After {
    waiting: Vec<Waiting>,
    /// What is being done at this moment, in case somebody has to be asked about it.
    pub doing: Option<Effect>,
    /// Where the mouse was when the click came, while it is made up for.
    pub cursor: Option<(i32, i32)>,
}

impl After {
    /// What is being done waits for this wish.
    pub fn remember(&mut self, desk: usize, wish: Wish) {
        if let Some(e) = self.doing.clone() {
            self.wait(desk, wish, Then::Effect(e));
        }
    }

    pub fn wait(&mut self, desk: usize, wish: Wish, then: Then) {
        // The last click counts. One who clicks five times does not want it five times.
        self.waiting.retain(|w| w.desk != desk);
        self.waiting.push(Waiting { desk, wish, then, cursor: crate::hand::cursor() });
    }

    fn take(&mut self, desk: usize, wish: &Wish) -> Option<Waiting> {
        let at = self.waiting.iter().position(|w| w.desk == desk && w.wish == *wish)?;
        Some(self.waiting.remove(at))
    }
}

impl App {
    /// Files were dropped, and the person has to be asked first.
    pub fn files_wait(&mut self, folder: String, order: Order) {
        let all = [Wish::Skin(self.desk.live.skin().asks.clone()), Wish::Change(folder.clone())];
        if let Some(w) = all.into_iter().find(|w| self.is_asked(w)) {
            self.leave.then.wait(self.desk.number, w, Then::Files(folder, order));
        }
    }

    pub(super) fn after_leave(&mut self, answered: Vec<(usize, Wish)>, allowed: bool) -> Result<()> {
        let found: Vec<Waiting> =
            answered.iter().filter_map(|(d, w)| self.leave.then.take(*d, w)).filter(|_| allowed).collect();
        for w in found {
            let Some(seat) = self.seat(|d| !d.own && d.number == w.desk) else { continue };
            self.leave.then.cursor = Some(w.cursor);
            self.at(seat, |a| {
                match w.then {
                    Then::Effect(e) => {
                        a.effect(e, &mut 0);
                        a.effects_now();
                    }
                    Then::Files(folder, order) => {
                        if a.may_change(&folder) {
                            a.desk.carry_out(folder, order);
                        } else {
                            // The folder can be a question of its own, after the one about the skin.
                            a.files_wait(folder, order);
                        }
                    }
                }
                a.desk.changed = true;
                Ok(())
            })?;
            self.leave.then.cursor = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_click_waits_and_only_for_its_own_wish() {
        let mut a = After::default();
        a.remember(1, Wish::Clips(Default::default()));
        assert!(a.waiting.is_empty(), "nothing was being done");
        a.doing = Some(Effect::ClearClips);
        a.remember(1, Wish::Clips(Default::default()));
        a.doing = Some(Effect::PutBack(7));
        a.remember(1, Wish::Clips(Default::default()));
        a.remember(2, Wish::Clips(Default::default()));
        assert!(a.take(1, &Wish::Change("Desktop".into())).is_none());
        assert!(matches!(
            a.take(1, &Wish::Clips(Default::default())).unwrap().then,
            Then::Effect(Effect::PutBack(7))
        ));
        assert!(
            a.take(1, &Wish::Clips(Default::default())).is_none()
                && a.take(2, &Wish::Clips(Default::default())).is_some()
        );
    }
}
