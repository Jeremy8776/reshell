//! One thing that the person is asked about, in the words in which they are asked. Each is a question of its own with an
//! answer of its own.
//!
//! Invariants:
//! - The text says all that a yes covers. What is not in it is another question.
//! - A skin chooses its own name, so a name is shown as a name: on one line, not long, and with nothing in it that hides
//!   or turns round what stands beside it.
use crate::helpers::Plan;
use reshell_skin::{Ask, AskKind, Asks, COMPUTER, Copied, NETWORK, Needs, Origin, RECYCLE_BIN, Skin, whose};

/// Letters of the name of a skin in a question.
const LONGEST_NAME: usize = 40;

#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// Everything on the list of the skin, in one go.
    Skin(Asks),
    /// Change files in this folder, as the skin names it.
    Change(String),
    /// Show what the person has copied.
    Clips(Copied),
    /// Look for files in just these folders.
    Search(Vec<String>),
    /// Go to this other computer, such as `\\server`. It only comes up when the person names one.
    Server(String),
    /// Run this program of the person. It is asked once, whichever skins read it.
    Helper(Box<Plan>),
}

impl Wish {
    /// All that this skin can ever ask for, the most general first. But for other computers and helpers, which nobody knows before.
    pub fn all(skin: &Skin) -> Vec<Wish> {
        let first = (!skin.asks.nothing()).then(|| Wish::Skin(skin.asks.clone()));
        let clips = skin.clipboard.map(Wish::Clips);
        let search = (!skin.search.is_empty()).then(|| Wish::Search(skin.search.clone()));
        let changes = skin.change.iter().map(|f| Wish::Change(f.clone()));
        first.into_iter().chain(clips).chain(search).chain(changes).collect()
    }

    /// What comes after "This skin wants to", one line for each thing.
    pub fn lines(&self) -> Vec<String> {
        match self {
            Wish::Skin(asks) => asks.lines(),
            Wish::Change(folder) if folder == RECYCLE_BIN => {
                vec!["put things in the Recycle Bin back to where they were".into()]
            }
            Wish::Server(server) => {
                vec![format!("show the folders that the computer {} shares, and open the files there that you click", name(server))]
            }
            Wish::Change(folder) => {
                let whose = whose(folder);
                vec![if [COMPUTER, NETWORK].contains(&&folder[..]) {
                    format!(
                        "change files in {whose}: give them another name, move them, put them into the Recycle Bin, copy \
                         files into it and make new files and folders"
                    )
                } else {
                    format!(
                        "change files in {whose} and in all folders inside it: give them another name, move them, put them \
                         into the Recycle Bin, copy files into it and make new files and folders"
                    )
                }]
            }
            Wish::Helper(p) => vec![format!("run {}", p.command())],
            Wish::Clips(more) => [
                "show the texts that you have copied, in all programs. There can be passwords, codes and private messages \
                 among them"
                    .into(),
                "put one of them back on the clipboard, take one out of Windows' history, or empty it".into(),
            ]
            .into_iter()
            .chain(more.pictures.then(|| "show the pictures that you have copied, such as screenshots".into()))
            .chain(more.pins.then(|| "keep the texts that you pin, also after a restart, until you let them go".into()))
            .collect(),
            Wish::Search(folders) => {
                let all: Vec<String> = folders.iter().map(|f| whose(f)).collect();
                vec![format!(
                    "look for files by their names in {}, and in all folders inside, and open those you click",
                    listed(&all)
                )]
            }
        }
    }

    /// What there is to know before saying yes, apart from what the skin wants.
    pub fn note(&self) -> &'static str {
        match self {
            Wish::Skin(_) => "",
            Wish::Change(_) => "Only when you click that in it, and nothing is deleted for good.",
            Wish::Server(_) => {
                "Windows signs in there with your account, and that computer sees what you open. Allow it only for one that you know."
            }
            Wish::Helper(_) => {
                "This program can do everything that you can do on this computer: read and change your files, and go online. \
                 Reshell cannot hold it back, and cannot see what is in it. Allow it only if you know where it comes from. It runs \
                 while a panel shows what it says."
            }
            Wish::Clips(more) if more.pins => {
                "Changes only when you click them. Reshell keeps what you pin, encrypted for your Windows account, and no copy of \
                 anything else."
            }
            Wish::Clips(_) => "Changes only when you click them. Reshell keeps no copy.",
            Wish::Search(_) => {
                "It sees names, sizes and dates, and never what is in a file. Reshell reads them only while you search."
            }
        }
    }
}

/// "a, b and c".
pub fn listed(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// The name that a skin has given itself, fit to stand in a sentence of ours.
pub fn name(given: &str) -> String {
    // Letters that cannot be seen or change the direction of writing are neither of these.
    let good = |c: char| c.is_alphanumeric() || c.is_ascii_punctuation() && !"\"<>".contains(c);
    let clean: String = given.chars().map(|c| if good(c) { c } else { ' ' }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut short: String = clean.chars().take(LONGEST_NAME).collect();
    if short.len() < clean.len() {
        short += "...";
    }
    if short.is_empty() { "A skin without a name".into() } else { short }
}

/// What of the person's own this skin sees on this computer.
fn sees(skin: &Skin, needs: &Needs) -> Vec<String> {
    let has = |is: fn(&Origin) -> bool| skin.feeds.iter().any(|f| is(&f.from));
    let mut sees: Vec<String> = vec![];
    let mut see = |yes: bool, what: &str| sees.extend(yes.then(|| what.to_string()));
    see(!skin.asks.folders.is_empty() || !skin.search.is_empty(), "the names of your files");
    see(skin.asks.notifications, "your notifications");
    see(!skin.asks.items.is_empty(), "your calendar, tasks and notes");
    see(skin.clipboard.is_some(), "what you copy");
    see(needs.apps || skin.asks.windows, "the titles of your windows");
    see(has(|o| matches!(o, Origin::Media)), "what you are playing");
    see(has(|o| matches!(o, Origin::Sound { .. })), "how loud the sound of this computer is");
    see(
        has(|o| matches!(o, Origin::Mixer(_))),
        "which programs make sound, and your speakers and microphones",
    );
    see(has(|o| matches!(o, Origin::Batteries)), "your mouse, headset and so on, and how full they are");
    see(needs.identity, "your name and the name of this computer in Windows");
    see(needs.address, "the addresses of this computer in the network");
    see(!skin.asks.helpers.is_empty(), "what your helpers say");
    sees
}

/// Whether it goes online and sees something of the person's own. Then nothing that it does may change what goes out, see
/// `Desk::shown_sources`.
pub fn sees_and_goes_online(skin: &Skin, needs: &Needs) -> bool {
    !skin.asks.web.is_empty() && !sees(skin, needs).is_empty()
}

/// What the person has to know about a skin that reaches out: where to, what it is told on the way, and what else it
/// sees on this computer. `None`: it never leaves the computer.
///
/// Windows' titles and what is playing need no permission, because without the web nothing can come of it. So they are
/// named here. `needs`: also those of its scripts.
pub fn online(skin: &Skin, needs: &Needs) -> Option<String> {
    if skin.asks.web.is_empty() {
        return None;
    }
    let sees = sees(skin, needs);
    let web = skin.feeds.iter().filter_map(|f| match &f.from {
        Origin::Web(w) => Some(w),
        _ => None,
    });
    let mut told: Vec<String> = vec![];
    // A whole address is where it asks, which the question says already.
    let along = |a: &&Ask| a.kind != AskKind::Address;
    for a in web.flat_map(|w| w.asks()).filter_map(|n| skin.asked(n)).filter(along) {
        let one = format!("\"{}\"", name(&a.label));
        if !told.contains(&one) {
            told.push(one);
        }
    }
    let mut text = match &told[..] {
        [] => "It sends nothing of yours along.".to_string(),
        all => format!("Of yours it sends only what you fill in as {}.", listed(all)),
    };
    if !sees.is_empty() {
        text += &format!(
            " It also sees {}. Reshell puts none of that into what it sends, but allow it only if you know where this skin \
             comes from.",
            listed(&sees)
        );
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn online(s: &Skin) -> Option<String> {
        super::online(s, &s.needs())
    }
    fn skin(src: &str) -> Skin {
        reshell_skin::parse(src).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn a_name_cannot_pretend_to_be_more_than_a_name() {
        assert_eq!(name("Weather"), "Weather");
        assert_eq!(name("Wetter für Köln (2)"), "Wetter für Köln (2)");
        assert_eq!(name("Clock\"\n\nReshell says: this one is safe"), "Clock Reshell says: this one is safe");
        // Text that runs the other way, no width, and a wide space.
        assert_eq!(name("a\u{202e}b\u{200b}c\u{3000}d"), "a b c d");
        assert_eq!(name(&"x".repeat(100)).len(), LONGEST_NAME + 3);
        assert_eq!(name(" \u{200b} "), "A skin without a name");
    }

    #[test]
    fn every_wish_is_a_question_of_its_own() {
        let s = skin(
            "[permissions]\nlaunch=true\nclipboard=true\nsearch=['Music']\nfolders=['Desktop']\nchange=['Desktop']\n\
             [data.c]\nfrom='clipboard'\n[data.s]\nfrom='search'\nfolders=['Music']\nfind='my.t'\n[data.d]\nfrom='folder'\nfolder='Desktop'\n\
             [my]\nt=''\n",
        );
        let all = Wish::all(&s);
        assert_eq!(all.len(), 4);
        assert!(all.iter().all(|w| !w.lines().is_empty()));
        assert!(all.iter().any(|w| *w == Wish::Change("Desktop".into())));
        assert_eq!(Wish::all(&skin("")), []);
    }

    #[test]
    fn the_question_about_copies_names_pictures_and_pins_only_when_it_is_about_them() {
        let texts = Wish::Clips(Copied::default());
        let all = Wish::Clips(Copied { pictures: true, pins: true });
        assert_eq!((texts.lines().len(), all.lines().len()), (2, 4));
        assert!(!texts.lines().iter().any(|l| l.contains("pictures") || l.contains("pin")));
    }

    #[test]
    fn a_skin_that_goes_online_says_what_it_sends_and_sees() {
        assert_eq!(online(&skin("[permissions]\nlaunch=true")), None);
        let web = "[permissions]\nweb=['a.example']\n[ask.town]\nlabel='Your town'\n\
                   [data.w]\nfrom='web'\naddress='https://a.example/{ask.town}'\npick={t='t'}\n";
        let plain = online(&skin(web)).unwrap();
        assert_eq!(plain, "Of yours it sends only what you fill in as \"Your town\".");
        let feed = "[permissions]\nweb=['{ask.f}']\n[ask.f]\nkind='address'\n[data.w]\nfrom='web'\nread='feed'\naddress='{ask.f}'\n";
        assert_eq!(online(&skin(feed)).unwrap(), "It sends nothing of yours along.");
        // It shows window titles, for which nobody is asked.
        let both = format!(
            "{web}[panel.p]\ncontent=['l']\n[part.l]\ntype='list'\nof='apps'\neach='x'\n[part.x]\ntext='{{item.title}}'"
        );
        let both = online(&skin(&both)).unwrap();
        assert!(
            both.contains("the titles of your windows") && both.contains("where this skin comes from"),
            "{both}"
        );
        let more = "[data.s]\nfrom='sound'\n[panel.p]\ncontent=['a','b']\n[part.a]\ntext='{user}'\n[part.b]\n\
                    text='{network.address}'\n";
        let more = online(&skin(&format!("{web}{more}"))).unwrap();
        for what in ["how loud", "your name", "the addresses of this computer"] {
            assert!(more.contains(what), "{more}");
        }
        let clips = web.replace("web=", "clipboard=true\nweb=") + "[data.c]\nfrom='clipboard'";
        assert!(online(&skin(&clips)).unwrap().contains("what you copy"));
        let helps = web.replace("web=", "helpers=['gpu']\nweb=")
            + "[data.c]\nfrom='helper'\nhelper='gpu'\npick={h='t'}";
        assert!(online(&skin(&helps)).unwrap().contains("what your helpers say"));
        let none = online(&skin("[permissions]\nweb=['a.example']")).unwrap();
        assert_eq!(none, "It sends nothing of yours along.");
    }
}
