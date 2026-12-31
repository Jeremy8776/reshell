//! The same pages in German, whose texts are longer than the English ones: what is on them, and that all of it can still be reached
//! at each size of the window.
use super::*;
use crate::words::tests::German;

#[test]
fn everything_can_be_reached_in_german_too() {
    let _german = German::new();
    let mut p = Page::new(&full(&[]), LEAST);
    p.click("to_settings");
    let mut says = vec![];
    p.scene().body.walk(&mut |n| says.extend(n.says.as_ref().map(|s| s.1.clone())));
    assert!(says.iter().any(|s| s.starts_with("Die Windows-Taskleiste ausblenden")), "{says:?}");
    everything_can_be_reached_on_every_screen();
}

/// The words "Width of" are not from the panel but from the crate that builds the picture.
#[test]
fn the_edge_of_the_list_has_a_german_name() {
    let _german = German::new();
    let mut body = Page::new(&full(&[]), LARGE).scene().body.clone();
    crate::words::handles(&mut body);
    let mut says = vec![];
    body.walk(&mut |n| says.extend(n.says.as_ref().map(|s| s.1.clone())));
    assert!(says.contains(&"Breite: die Liste der Skins".to_string()), "{says:?}");
    assert!(!says.iter().any(|s| s.starts_with("Width")), "{says:?}");
}

#[test]
fn german_themes_and_folders_can_be_reached_too() {
    let _german = German::new();
    themes_have_their_buttons();
    themes_stand_in_groups_that_can_all_be_reached();
    all_that_comes_with_reshell_fits_under_its_roof();
}

#[test]
fn each_german_page_has_what_belongs_to_it() {
    let _german = German::new();
    each_page_has_what_belongs_to_it();
    folders_lead_to_skins_and_back();
    a_newer_version_has_its_buttons_for_the_keyboard();
    layouts_have_their_buttons();
    a_copy_changes_nothing_of_windows();
    a_page_has_no_more_than_the_skin_needs();
}

#[test]
fn the_german_pages_with_one_job_can_be_read_to_the_end() {
    use super::single::*;
    let _german = German::new();
    connections_have_their_buttons();
    a_package_is_looked_at_before_its_button();
    a_skin_is_passed_on_from_its_page();
    news_of_the_base_lead_to_a_page_with_the_button();
    live_values_can_be_read_to_the_end();
    a_sign_in_has_its_buttons();
    a_safe_start_shows_its_skins_first();
}
