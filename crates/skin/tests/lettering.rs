//! What a skin says about its letters: italic, spacing, capitals, shadow, outline, both sides, and fonts.
mod common;
use common::Desk;
use reshell_skin::*;

fn text(d: &Desk, key: &str) -> (Text, Look) {
    let n = d.node(key);
    let Art::Text(t) = n.art else { panic!("{key} is no text") };
    (t, n.look)
}

fn one(part: &str) -> Desk {
    Desk::new(&format!("[panel.p]\ncontent=['t']\n[part.t]\ntext='One two'\n{part}"))
}

fn wrong(part: &str) -> String {
    parse(&format!("[panel.p]\ncontent=['t']\n[part.t]\n{part}")).unwrap_err().to_string()
}

#[test]
fn text_without_any_of_it_is_as_plain_as_ever() {
    let (t, look) = text(&one(""), "p@7/t");
    assert!(t.face.plain() && t.spread.is_empty() && t.shadow.is_none() && t.outline.is_none());
    assert_eq!((look.shade.a, look.rim.a), (0.0, 0.0));
}

#[test]
fn a_part_says_how_its_letters_look() {
    let d = one("italic=true\nletter_spacing=3\nfont='Inter'\ntext_case='upper'\n\
                 text_shadow={color='#00000080', x=2, y=3, blur=6}\ntext_outline='#ff0000'\ntext_outline_width=2\n");
    let (t, look) = text(&d, "p@7/t");
    assert_eq!((t.face.italic, t.face.spacing, t.face.font.as_deref()), (true, 3.0, Some("Inter")));
    assert_eq!(t.lines[0].0, "ONE TWO");
    assert_eq!((t.shadow, t.outline), (Some(Cast { x: 2.0, y: 3.0, blur: 6.0 }), Some(2.0)));
    assert_eq!((look.shade.hex(), look.rim.hex()), ("#000000".into(), "#ff0000".into()));
    // A screen reader says the words, and does not spell capitals.
    assert_eq!(d.node("p@7/t").says, Some((Role::Text, "One two".into())));
    // Seven letters have six gaps, and only those take room.
    let wide = |part: &str| d.node("p@7/t").rect.w - one(part).node("p@7/t").rect.w;
    assert_eq!(wide(""), 18.0);
    assert_eq!(wide("letter_spacing=3\n"), 0.0, "neither the shadow nor the outline moves anything");
}

#[test]
fn a_colour_alone_is_a_soft_shadow() {
    let (t, _) = text(&one("text_shadow='#000000'\n"), "p@7/t");
    assert_eq!(t.shadow, Some(Cast::default()));
    assert!(text(&one("text_shadow='none'\n"), "p@7/t").0.shadow.is_none());
}

#[test]
fn holders_pass_all_of_it_on_and_a_part_can_say_no() {
    let d = Desk::new(
        "[colors]\ndark='#101010'\n[panel.p]\ncontent=['r']\nitalic=true\nletter_spacing=1\n\
         [part.r]\ntype='row'\ncontent=['a','b']\ntext_shadow='dark'\ntext_outline='dark'\ntext_case='lower'\n\
         [part.a]\ntext='Aa'\n[part.b]\ntext='Bb'\nitalic=false\ntext_shadow='none'\ntext_case='none'\n",
    );
    let (a, look) = text(&d, "p@7/r/a");
    assert!(a.face.italic && a.shadow.is_some() && a.outline == Some(1.0));
    assert_eq!((&a.lines[0].0[..], a.face.spacing, look.shade.hex()), ("aa", 1.0, "#101010".into()));
    let (b, _) = text(&d, "p@7/r/b");
    assert!(!b.face.italic && b.shadow.is_none() && b.outline.is_some());
    assert_eq!(b.lines[0].0, "Bb");
}

#[test]
fn a_theme_reaches_shadow_and_outline_by_their_names() {
    let src = "[colors]\nglow='#ffffff'\n[panel.p]\ncontent=['t']\n[part.t]\ntext='x'\ntext_shadow='glow'\ntext_outline='glow'\n";
    let mut d = Desk::new(src);
    let theme = Colors::from([("glow".to_string(), Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 })]);
    d.skin = parse_under(src, &theme).unwrap();
    let look = text(&d, "p@7/t").1;
    assert_eq!((look.shade.hex(), look.rim.hex()), ("#ff0000".into(), "#ff0000".into()));
}

#[test]
fn a_state_changes_the_colour_and_leaves_the_rest() {
    let mut d =
        one("text_shadow={color='#000000', blur=9}\nwhen.hover={text_shadow='#ff0000', italic=true}\n");
    d.mouse("p@7/t");
    let (t, look) = text(&d, "p@7/t");
    assert_eq!((t.shadow.unwrap().blur, look.shade.hex()), (9.0, "#ff0000".into()));
    assert!(t.face.italic);
}

#[test]
fn a_shadow_that_is_only_there_on_the_way_out_has_a_form_from_the_start() {
    let d = one("when.gone={text_shadow='#ff0000'}\n");
    let n = d.node("p@7/t");
    let Art::Text(t) = &n.art else { panic!() };
    assert_eq!(
        (t.shadow, n.look.shade.a, n.to.unwrap().0.shade.hex()),
        (Some(Cast::default()), 0.0, "#ff0000".into())
    );
}

#[test]
fn both_sides_are_for_text_that_goes_on_in_a_new_line() {
    let d = Desk::new(
        "[panel.p]\ncontent=['t']\n[part.t]\ntext='aa bb cc dd'\nwidth=60\nwrap=true\ntext_align='justify'\n",
    );
    let (t, _) = text(&d, "p@7/t");
    // 10 for each letter: "aa bb" is 50 wide, so its space gets the other 10. The last line keeps its own.
    assert_eq!(t.lines.iter().map(|l| &l.0[..]).collect::<Vec<_>>(), ["aa bb", "cc dd"]);
    assert_eq!((t.align, &t.spread[..]), (Align::Fill, &[10.0, 0.0][..]));
}

#[test]
fn mistakes_are_named() {
    assert!(wrong("text='x'\ntext_shadow={blur=3}\n").contains("needs a colour"));
    assert!(wrong("text='x'\ntext_shadow={color='#000', blur=30}\n").contains("0 to 20"));
    assert!(wrong("text='x'\ntext_shadow={color='#000', size=3}\n").contains("size"));
    assert!(wrong("text='x'\ntext_outline_width=9\n").contains("0.5 to 8"));
    assert!(wrong("text='x'\nletter_spacing=51\n").contains("-5 to 50"));
    assert!(wrong("text='x'\ntext_case='title'\n").contains("\"upper\""));
    assert!(wrong("text='x'\nitalic='yes'\n").contains("true or false"));
    // What somebody types is theirs, and is one line.
    assert!(wrong("type='field'\nvalue='my.x'\ntext_case='upper'\n").contains("text_case"));
    assert!(wrong("type='field'\nvalue='my.x'\ntext_align='justify'\n").contains("text_align"));
    assert!(wrong("type='icon'\nsymbol='E700'\nitalic=true\n").contains("italic"));
}

#[test]
fn all_fonts_of_a_skin_are_known() {
    let src = "font='Base'\n[panel.p]\nfont='Panel'\ncontent=['t']\n[part.t]\ntext='x'\nwhen.hover={font='Hover'}\n\
               [part.u]\ntext='y'\nfont=''\n";
    let skin = parse_telling(src, &Colors::new()).unwrap().0;
    assert_eq!(skin.fonts().into_iter().collect::<Vec<_>>(), ["Base", "Hover", "Panel"]);
}
