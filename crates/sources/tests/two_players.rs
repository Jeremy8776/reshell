//! Two players of one program, such as two windows of the same player: Windows gives both the same name.
//! By hand, because Windows shows them to everybody meanwhile, and the media keys go to them for three seconds:
//! `cargo test -p reshell-sources --test two_players -- --ignored`. They play nothing at all.
use reshell_sources::*;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use windows::Foundation::TypedEventHandler;
use windows::Media::Playback::MediaPlayer;
use windows::Media::{
    MediaPlaybackStatus as Status, MediaPlaybackType, SystemMediaTransportControls as Controls,
    SystemMediaTransportControlsButton as Pressed,
};
use windows::core::HSTRING;

const TITLES: [&str; 2] = ["Reshell test A", "Reshell test B"];

struct Silent {
    player: MediaPlayer,
    controls: Controls,
}

impl Silent {
    fn new(title: &str) -> Silent {
        let player = MediaPlayer::new().unwrap();
        // Otherwise it switches the buttons off, because there is no song.
        player.CommandManager().unwrap().SetIsEnabled(false).unwrap();
        let controls = player.SystemMediaTransportControls().unwrap();
        controls.SetIsPlayEnabled(true).unwrap();
        controls.SetIsPauseEnabled(true).unwrap();
        let does =
            TypedEventHandler::new(
                |c: windows::core::Ref<Controls>,
                 e: windows::core::Ref<
                    windows::Media::SystemMediaTransportControlsButtonPressedEventArgs,
                >| {
                    let pause = e.ok()?.Button()? == Pressed::Pause;
                    c.ok()?.SetPlaybackStatus(if pause { Status::Paused } else { Status::Playing })
                },
            );
        controls.ButtonPressed(&does).unwrap();
        controls.SetPlaybackStatus(Status::Paused).unwrap();
        let shown = controls.DisplayUpdater().unwrap();
        shown.SetType(MediaPlaybackType::Music).unwrap();
        shown.MusicProperties().unwrap().SetTitle(&HSTRING::from(title)).unwrap();
        shown.Update().unwrap();
        controls.SetIsEnabled(true).unwrap();
        Silent { player, controls }
    }
    fn plays(&self) -> bool {
        self.controls.PlaybackStatus() == Ok(Status::Playing)
    }
}

impl Drop for Silent {
    fn drop(&mut self) {
        let _ = self.controls.SetIsEnabled(false);
        let _ = self.player.Close();
    }
}

/// What is shown as in use, once nothing has changed for half a second. Titles of others stay out of it.
fn shown(news: &Receiver<Answer<Playing>>, last: &mut String) -> String {
    let began = Instant::now();
    while let Ok(n) = news.recv_timeout(Duration::from_millis(500)) {
        let p = n.expect("Windows answers");
        let title = p.current.map(|i| p.players[i].title.clone()).unwrap_or_default();
        *last = if TITLES.contains(&title.as_str()) { title } else { "somebody else's".into() };
        if began.elapsed() > Duration::from_secs(3) {
            break;
        }
    }
    last.clone()
}

#[test]
#[ignore = "two players that everybody sees for three seconds"]
fn the_button_belongs_to_the_player_that_is_shown() {
    let (tx, news) = channel();
    let mut m = Media::new(move |n| {
        let _ = tx.send(n);
    });
    let (a, b) = (Silent::new(TITLES[0]), Silent::new(TITLES[1]));
    let mut last = String::new();
    m.watch(Some(false));
    shown(&news, &mut last);
    a.controls.SetPlaybackStatus(Status::Playing).unwrap();
    assert_eq!(shown(&news, &mut last), TITLES[0]);
    b.controls.SetPlaybackStatus(Status::Playing).unwrap();
    let title = shown(&news, &mut last);

    assert!(TITLES.contains(&title.as_str()), "nothing pressed: {title}");
    m.press(Button::Play);
    std::thread::sleep(Duration::from_millis(500));
    let plays = [a.plays(), b.plays()];
    assert_eq!(plays, [title != TITLES[0], title != TITLES[1]], "pressed pause while {title} was shown");
    // The one that began last is in use.
    assert_eq!(title, TITLES[1]);
}
