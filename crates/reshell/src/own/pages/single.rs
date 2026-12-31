//! Tests of the pages that have one job each: connections, packages, the base, live values, a sign-in and a safe start.
use super::*;

#[test]
pub fn connections_have_their_buttons() {
    let mut p = Page::new(&full(&[]), LARGE);
    p.click("to_connections");
    let new = ["connect_field", "sign_service", "connect_paste", "connect_file"];
    let rows = ["connect_again", "connect_remove", "connect_again", "connect_remove", "connect_keep"];
    let all = SIDE.into_iter().chain(FRAME).chain(new).chain(rows).chain(["connect_sure"]);
    assert_eq!(p.stops(), all.collect::<Vec<_>>());
    // Where it can be put right, but not while it is asked about.
    let Some(Val::List(rows)) = p.session.my.get_mut("connections") else { panic!() };
    rows.iter_mut().for_each(|r| _ = r.insert("mend".into(), Val::Text("help.example.org".into())));
    assert_eq!(p.stops().iter().filter(|s| *s == "connect_mend").count(), 2);
}

#[test]
pub fn a_package_is_looked_at_before_its_button() {
    let mut p = Page::new(&full(&[]), LARGE);
    p.click("add_skins");
    let all = |more: &[&'static str]| {
        SIDE.into_iter()
            .chain(FRAME)
            .chain(["package_open", "skins_folder"])
            .chain(more.iter().copied())
            .collect::<Vec<_>>()
    };
    assert_eq!(p.stops(), all(&["package_update", "package_beside", "package_drop"]));
    for area in [LARGE, SMALL, LEAST] {
        p.area = area;
        p.all_in_reach();
    }
    p.session.my.insert("package_old".into(), Val::Text(String::new()));
    assert_eq!(p.stops(), all(&["package_install", "package_drop"]));
    p.session.my.insert("package".into(), Val::Flag(false));
    assert_eq!(p.stops(), all(&[]));
}

#[test]
pub fn a_skin_is_passed_on_from_its_page() {
    let mut p = Page::new(&full(&[]), LARGE);
    p.click("more_head");
    p.click("share");
    let fields = ["share_field_name", "share_field_author", "share_field_version", "share_field_licence"];
    let all = |first: &[&'static str], last: &[&'static str]| {
        let all = SIDE.into_iter().chain(FRAME).chain(first.iter().copied()).chain(fields);
        all.chain(["share_save"]).chain(last.iter().copied()).collect::<Vec<_>>()
    };
    assert_eq!(p.stops(), all(&["share_one", "share_all"], &["share_show"]));
    for area in [LARGE, SMALL, LEAST] {
        p.area = area;
        p.all_in_reach();
    }
    p.session.my.insert("share_in_pack".into(), Val::Flag(false));
    p.session.my.insert("share_made".into(), Val::Text(String::new()));
    assert_eq!(p.stops(), all(&[], &[]));
}

/// Quiet as long as there is nothing new, and then a line with a way to the page.
#[test]
pub fn news_of_the_base_lead_to_a_page_with_the_button() {
    let mut p = Page::new(&Facts { ever: true, opens: false, ..facts(&[], None) }, LARGE);
    let before = p.stops();
    p.session.my.extend(crate::own::base_page::made());
    let after = p.stops();
    let new: Vec<&String> = after.iter().filter(|s| !before.contains(s)).collect();
    assert_eq!(new, ["base_see", "base_quiet"]);
    p.click("base_see");
    let ends = |p: &Page| p.stops()[SIDE.len() + FRAME.len()..].to_vec();
    assert_eq!(ends(&p), ["base_update", "base_not_now"]);
    for area in [LARGE, SMALL, LEAST] {
        p.area = area;
        p.all_in_reach();
    }
    // Without a plan there is nothing to press, and after an update neither.
    p.session.my.insert("base_can".into(), Val::Flag(false));
    assert!(ends(&p).is_empty());
    p.session.my.insert("base_can".into(), Val::Flag(true));
    p.session.my.insert("base_done".into(), Val::Text("It is done. ".repeat(20)));
    assert!(ends(&p).is_empty());
    // After "Not now" only the part for makers has the way.
    p.go("skin");
    p.session.my.insert("base_news".into(), Val::Flag(false));
    p.session.my.insert("base_quiet".into(), Val::Flag(true));
    assert_eq!(p.stops(), before);
    p.click("more_head");
    assert!(p.stops().contains(&"base_see".into()));
}

#[test]
pub fn live_values_can_be_read_to_the_end() {
    let mut p = Page::new(&full(&[]), LARGE);
    p.click("more_head");
    p.click("live");
    assert_eq!(p.stops(), SIDE.into_iter().chain(FRAME).collect::<Vec<_>>());
    for area in [LARGE, SMALL, LEAST] {
        p.area = area;
        p.all_in_reach();
        let mut lines = 0;
        p.scene().body.walk(&mut |n| {
            lines += usize::from(n.part.is_some_and(|i| p.skin.parts[i].name == "live_line"));
        });
        assert_eq!(lines, 40);
    }
}

#[test]
pub fn a_sign_in_has_its_buttons() {
    let mut p = Page::new(&full(&[]), LARGE);
    p.click("to_connections");
    let turn = |p: &mut Page, client: bool, waits: bool| {
        for (n, on) in [("sign_client", client), ("sign_page", client), ("sign_waits", waits)] {
            p.session.my.insert(n.into(), Val::Flag(on));
        }
        p.stops().into_iter().filter(|s| s.starts_with("sign_")).collect::<Vec<_>>()
    };
    let client = ["sign_service", "sign_register", "sign_file", "sign_paste", "sign_cancel"];
    assert_eq!(turn(&mut p, true, false), client);
    assert_eq!(turn(&mut p, false, true), ["sign_service", "sign_open", "sign_other", "sign_cancel"]);
    let Some(Val::List(rows)) = p.session.my.get_mut("connections") else { panic!() };
    rows[0].insert("sign".into(), Val::Flag(true));
    assert_eq!(turn(&mut p, false, false), ["sign_service", "sign_again"]);
}

#[test]
pub fn a_safe_start_shows_its_skins_first() {
    use crate::safe::{Safe, Why, values};
    let at = crate::own::Browse::default();
    let mut p = Page::new(&Facts { at: &at, ..full(&[]) }, LEAST);
    let usual = p.stops();
    let were = vec![PathBuf::from("skins/a/skin.toml"), PathBuf::from("skins/b/skin.toml")];
    p.session.my.extend(values(Some(&Safe::new(Why::Crashes, were)), &[], |_| None));
    let more: Vec<_> = p.stops().into_iter().skip(SIDE.len() + FRAME.len()).take(4).collect();
    assert_eq!(more, ["switch", "switch", "safe_again", "safe_leave"]);
    assert_eq!(p.stops().len(), usual.len() + 4, "the rest is there as well");
}
