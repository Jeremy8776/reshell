//! Panels that another program may open.
use reshell_skin::*;

fn quiet(src: &str) -> bool {
    parse(src).unwrap_or_else(|e| panic!("{e}")).opens_quietly(0)
}

#[test]
fn a_panel_that_starts_something_is_not_opened_from_outside() {
    assert!(quiet("[panel.a]"));
    assert!(quiet("[panel.a]\non.open = ['clear a.loud', 'wait 200']"));
    let programs = "[permissions]\nprograms = ['notepad']\n";
    assert!(!quiet(&format!("{programs}[panel.a]\non.open = 'start notepad'")));
    assert!(!quiet(&format!("{programs}[panel.a]\non.close = ['wait 9000', 'start notepad']")));
    // Only what opening it does counts, not its buttons.
    assert!(quiet(&format!("{programs}[panel.a]\non.click = 'start notepad'")));
}

#[test]
fn it_cannot_be_done_by_way_of_another_panel_either() {
    let far = "[permissions]\nprograms = ['notepad']\n[panel.a]\non.open = 'open b'\n[panel.b]\non.open = 'open c'\n\
               [panel.c]\non.open = ['close a', 'start notepad']\n";
    assert!(!quiet(far));
    let script = "[permissions]\nprograms = ['notepad']\n[panel.a]\nscript = 'x.luau'\non.open = 'run hello'\n\
                  [panel.b]\non.open = 'start notepad'\n";
    assert!(!quiet(script), "the script could open that one");
    assert!(quiet("[panel.a]\nscript = 'x.luau'\non.open = 'run hello'\n[panel.b]"));
}

#[test]
fn what_a_panel_does_by_itself_while_it_is_open_counts_too() {
    let programs = "[permissions]\nprograms = ['notepad']\n";
    let timer = format!("{programs}[panel.a]\non.timer = {{ every = 1, do = 'start notepad' }}");
    assert!(!quiet(&timer));
    assert!(parse(&timer).unwrap().closes_quietly(0), "it is over when the panel closes");
    let change = format!(
        "{programs}[my]\nx = 0\n[panel.a]\ncontent = ['p']\n[part.p]\ntext = 'p'\non.change = {{ of = 'my.x', do = 'start notepad' }}"
    );
    assert!(!quiet(&change), "of a part as well");
    assert!(quiet(
        "[my]\nx = 0\n[panel.a]\nscript = 'x.luau'\non.change = { of = 'my.x', do = 'run hello' }"
    ));
}

#[test]
fn every_skin_of_ours_can_be_opened_from_outside() {
    let skins = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins");
    for one in std::fs::read_dir(skins).unwrap().flatten() {
        let text = std::fs::read_to_string(one.path().join("skin.toml")).unwrap();
        let skin = parse(&text).unwrap();
        for p in 0..skin.panels.len() {
            assert!(skin.opens_quietly(p), "{} {}", one.path().display(), skin.panels[p].name);
        }
    }
}
