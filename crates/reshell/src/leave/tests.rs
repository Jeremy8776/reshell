use super::values::values;
use super::*;
use reshell_skin::{Area, Asks, Data, Measure, Name, Rect, Role, Scene, Session, Stage, World};

fn wants(program: &str) -> Wish {
    Wish::Skin(Asks { programs: vec![program.into()], ..Default::default() })
}
fn row(desk: usize, wish: Wish, online: bool) -> Row {
    let online = online.then(|| "It sends nothing of yours along.".to_string());
    Row { id: 0, desk, name: format!("Skin {desk}"), folder: "D:\\x".into(), wish, online, asked: true }
}
fn after(t: Instant, ms: u64) -> Instant {
    t + Duration::from_millis(ms)
}
fn ids(rows: &[Row]) -> Vec<usize> {
    rows.iter().map(|r| r.desk).collect()
}

/// Two that stay here, one that goes online, first in the list on purpose.
fn three(now: Instant) -> Leave {
    let mut l = Leave::default();
    l.follow(
        vec![
            row(1, wants("a"), true),
            row(2, wants("b"), false),
            row(3, Wish::Clips(Default::default()), false),
        ],
        now,
    );
    l
}

#[test]
fn nothing_is_allowed_by_a_click_that_comes_too_early() {
    let t = Instant::now();
    let mut l = three(t);
    let id = Some(l.rows[0].id);
    assert!(l.chosen("leave_yes", id, after(t, 499)).is_empty() && l.chosen("leave_all", None, t).is_empty());
    assert_eq!(l.chosen("leave_yes", id, after(t, 500)).len(), 1);
    // A no can be given at once.
    assert_eq!((l.chosen("leave_no", id, t).len(), l.chosen("leave_none", None, t).len()), (1, 3));
    // The first one is answered, and the next one slips under the mouse.
    let rest = l.rows[1..].to_vec();
    assert!(l.follow(rest, after(t, 600)));
    let first = l.rows[0].id;
    let next = Some(first);
    assert!(l.chosen("leave_yes", next, after(t, 1000)).is_empty());
    assert_eq!(l.chosen("leave_yes", next, after(t, 1100)).len(), 1);
    // The same rows again are no news, and their numbers stay.
    let same = l.rows.clone();
    assert!(!l.follow(same, after(t, 2000)));
    assert_eq!((l.rows[0].id, l.since), (first, Some(after(t, 600))));
}

#[test]
fn a_yes_is_for_what_was_shown() {
    let t = Instant::now();
    let mut l = three(t);
    let first = l.rows[0].clone();
    // The skin was changed on the disk, and wants another program now.
    l.follow(vec![row(first.desk, wants("evil"), false)], after(t, 5000));
    assert_ne!(l.rows[0].id, first.id);
    assert!(l.chosen("leave_yes", Some(first.id), after(t, 9000)).is_empty());
    assert!(l.chosen("leave_yes", None, after(t, 9000)).is_empty());
}

#[test]
fn allow_all_leaves_out_what_goes_online() {
    let t = Instant::now();
    let l = three(t);
    assert_eq!(ids(&l.rows), [2, 3, 1], "what goes online stands last");
    let all = l.chosen("leave_all", None, after(t, 1000));
    // Jeremy may turn this round. Then the button says so by itself.
    let expected: &[usize] = if ALL_COVERS_ONLINE { &[2, 3, 1] } else { &[2, 3] };
    assert_eq!(ids(&all), expected);
    let says = |rows: &[Row]| values(rows)["all"].show();
    assert_eq!(
        says(&l.rows),
        if ALL_COVERS_ONLINE { "Allow all 3" } else { "Allow all 2 that stay offline" }
    );
    assert_eq!(says(&l.rows[..2]), "Allow all 2");
    // For a single one its own button does.
    assert_eq!(says(&l.rows[..1]), "");
}

#[test]
fn a_yes_that_could_not_be_kept_lets_no_click_go_on() {
    let mut l = Leave::default();
    let r = row(1, Wish::Clips(Default::default()), false);
    for (kept, allowed, over) in
        [(true, true, true), (true, false, true), (false, false, true), (false, true, false)]
    {
        l.asked =
            vec![(1, Wish::Clips(Default::default())), (2, Wish::Clips(Default::default())), (1, wants("a"))];
        assert_eq!(l.answered(&r, kept, allowed), over, "kept {kept}, allowed {allowed}");
        // Nobody is asked the same again at once, and the others still wait.
        assert_eq!(l.asked, [(2, Wish::Clips(Default::default())), (1, wants("a"))]);
    }
    let p = program(1);
    l.asked = vec![(1, p.wish.clone()), (2, p.wish.clone()), (2, Wish::Clips(Default::default()))];
    l.answered(&p, true, true);
    assert_eq!(
        l.asked,
        [(2, Wish::Clips(Default::default()))],
        "one answer about a program is for all skins"
    );
}

fn program(desk: usize) -> Row {
    let plan = crate::helpers::tests::plan("gpu", "'gpu.py', '/all of it'");
    row(desk, Wish::Helper(Box::new(plan)), false)
}

#[test]
fn a_program_is_shown_whole_and_nobody_allows_it_together_with_others() {
    let t = Instant::now();
    let mut l = Leave::default();
    l.follow(vec![row(1, wants("a"), false), row(2, Wish::Clips(Default::default()), false), program(1)], t);
    assert!(l.rows[0].is_program(), "it stands first");
    assert_eq!(ids(&l.chosen("leave_all", None, after(t, 1000))), [1, 2]);
    assert_eq!(l.chosen("leave_none", None, t).len(), 3);
    assert_eq!(values(&l.rows)["all"].show(), "Allow the other 2");
    let (_, scene) = scene(&l.rows[..1], (1600.0, 900.0));
    let mut said = vec![];
    scene.body.walk(&mut |n| said.extend(n.says.as_ref().map(|s| s.1.clone())));
    let said = said.join("\n");
    for part in [
        "May this program run?",
        "Run your helper \"Graphics card\"?",
        "gpu.py \"/all of it\"",
        "everything that you can do",
    ] {
        assert!(said.contains(part), "{part}\n{said}");
    }
}

/// About as wide as those of Windows.
struct Letters;
impl Measure for Letters {
    fn line(&self, text: &str, size: f32, _: u16) -> (f32, f32) {
        (text.chars().count() as f32 * size * 0.47, (size * 1.36).round())
    }
}

fn scene(rows: &[Row], size: (f32, f32)) -> (Skin, Scene) {
    let skin = skin().unwrap();
    let mut session = Session::default();
    session.adopt(&skin);
    session.my.extend(values(rows));
    let who = Who { panel: MAIN, screen: 7, key: "main@7".into(), app: None, event: Record::new() };
    session.run(&skin, &[Action::Panel(Switch::On, MAIN)], &who, Instant::now());
    let data = Data::default();
    let world = World::of(&data);
    let stage = Stage { skin: &skin, session: &session, world: &world, m: &Letters };
    let scene = stage.build(MAIN, Area { id: 7, size }, &[]);
    (skin, scene)
}

fn buttons(rows: &[Row], size: (f32, f32)) -> Vec<String> {
    let (skin, scene) = scene(rows, size);
    let mut out = vec![];
    scene.body.walk(&mut |n| {
        if n.says.as_ref().is_some_and(|s| s.0 == Role::Button) {
            out.extend(n.part.map(|p| skin.parts[p].name.clone()));
        }
    });
    out
}

#[test]
fn a_no_comes_before_each_yes() {
    let l = three(Instant::now());
    let all = buttons(&l.rows, (1600.0, 900.0));
    assert_eq!(all, ["close", "no", "yes", "no", "yes", "no", "yes", "none", "all"]);
    assert_eq!(buttons(&l.rows[..1], (1600.0, 900.0)), ["close", "no", "yes"]);
    // Nobody can allow several that go online with one click.
    let online = [row(1, wants("a"), true), row(2, wants("b"), true)];
    let all = buttons(&online, (1600.0, 900.0));
    assert_eq!(all.contains(&"all".to_string()), ALL_COVERS_ONLINE);
}

#[test]
fn the_buttons_below_stay_in_reach_on_a_small_screen() {
    let rows: Vec<Row> = (1..15).map(|i| row(i, Wish::Clips(Default::default()), i % 3 == 0)).collect();
    for size in [(853.0, 432.0), (2560.0, 1400.0)] {
        let (skin, scene) = scene(&rows, size);
        let room = Rect { x: 0.0, y: 0.0, w: size.0, h: size.1 };
        let mut seen = 0;
        scene.body.walk(&mut |n| {
            let name = n.part.map(|p| &skin.parts[p].name[..]);
            if matches!(name, Some("close" | "none" | "all")) {
                let t = n.touch;
                seen += 1;
                assert!(
                    t.y >= room.y && t.bottom() <= room.h && t.x >= 0.0 && t.right() <= room.w,
                    "{name:?} {t:?}"
                );
            }
        });
        assert_eq!(seen, 3, "{size:?}");
        assert!(scene.body.rect.h <= size.1);
    }
}

#[test]
fn everything_that_the_window_shows_is_given() {
    let skin = skin().unwrap();
    assert_eq!(skin.panels.len(), 1);
    // `App::obey_leave` answers each of them.
    let used: Vec<&str> = skin.runs(MAIN).into_iter().collect();
    assert_eq!(used, ["leave_all", "leave_no", "leave_none", "leave_yes"]);
    let l = three(Instant::now());
    let given = values(&l.rows);
    for n in skin.names() {
        assert!(!matches!(n, Name::My(n) if !given.contains_key(n)), "{n:?}");
    }
}

#[test]
fn each_question_says_what_it_is_about() {
    let l = three(Instant::now());
    let (_, scene) = scene(&l.rows, (1600.0, 900.0));
    let mut said = vec![];
    scene.body.walk(&mut |n| said.extend(n.says.as_ref().map(|s| s.1.clone())));
    let said = said.join("\n");
    for part in
        ["\"Skin 1\" wants to", "start a", "texts that you have copied", "Goes online", "It sends nothing"]
    {
        assert!(said.contains(part), "{part}\n{said}");
    }
}
