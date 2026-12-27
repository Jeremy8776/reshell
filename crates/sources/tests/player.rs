//! With a real player, by hand: `cargo test -p reshell-sources --test player -- --ignored --nocapture`.
//! Prints how long the texts are and never what they say. It presses pause and play, so use a song of your own.
use reshell_sources::*;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

#[test]
#[ignore = "needs a program that plays something, and pauses it"]
fn a_real_player() {
    let (tx, news) = channel();
    let mut m = Media::new(move |n| {
        let _ = tx.send(n);
    });
    m.watch(Some(true));
    let began = Instant::now();
    let mut pressed = false;
    let (mut playing, mut paused) = (0, 0);
    while began.elapsed() < Duration::from_secs(9) {
        if !pressed && began.elapsed() > Duration::from_secs(4) {
            pressed = true;
            println!("pressing pause");
            m.press(Button::Play);
        }
        let Ok(n) = news.recv_timeout(Duration::from_millis(200)) else { continue };
        let p = n.expect("Windows answers");
        let sizes: Vec<_> = p.covers.iter().map(|c| c.1.len()).collect();
        println!(
            "{:5} ms: {} players, in use {:?}, new covers {sizes:?}",
            began.elapsed().as_millis(),
            p.players.len(),
            p.current
        );
        for (i, one) in p.players.iter().enumerate() {
            let long = [&one.app, &one.title, &one.artist, &one.album].map(|t| t.chars().count());
            let cover = one.cover.is_some();
            println!(
                "   letters {long:?}, plays {}, at {:?} of {:?}, cover {cover}",
                one.playing, one.position, one.length
            );
            if p.current == Some(i) {
                if one.playing { playing += 1 } else { paused += 1 }
            }
        }
    }
    m.press(Button::Play);
    std::thread::sleep(Duration::from_millis(500));
    assert!(playing >= 3 && paused >= 1, "played {playing} and paused {paused} times");
}
