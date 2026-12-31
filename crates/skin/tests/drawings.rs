//! What may be in a drawing, and what comes out of it.
use reshell_skin::svg::*;

fn good(inner: &str) -> String {
    drawing(format!("<svg viewBox=\"0 0 24 24\">{inner}</svg>").as_bytes())
        .unwrap_or_else(|p| panic!("{inner}: {p}"))
}
fn bad(inner: &str) -> String {
    let made = drawing(format!("<svg viewBox=\"0 0 24 24\">{inner}</svg>").as_bytes());
    made.expect_err(&format!("this went through: {inner}")).message
}

#[test]
fn a_drawing_is_written_anew_and_notes_are_left_out() {
    let src = "\u{feff}<?xml version=\"1.0\"?>\n<!-- by a program -->\n<svg xmlns='http://www.w3.org/2000/svg' xmlns:ink='http://x' width='48' height='48px' role='img' ink:v='1'>\
               <title>Heart &amp; soul</title><ink:view a='b'><g/></ink:view><metadata><rdf:RDF><x>y</x></rdf:RDF></metadata>\
               <g style='fill: #ff0000; stroke:none;font-size:3px' fill='blue'>\n<path d='M0 0\nL5-5e1z' data-name='a'/></g></svg>\n";
    assert_eq!(
        drawing(src.as_bytes()).unwrap(),
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox=\"0 0 48 48\"><g fill=\"#ff0000\" stroke=\"none\"><path d=\"M0 0 L5-5e1z\"/></g></svg>"
    );
}

#[test]
fn gradients_and_cut_outs_refer_to_the_file_itself() {
    let out = good(
        "<defs><linearGradient id='a'><stop offset='0' stop-color='red'/></linearGradient><linearGradient id='b' xlink:href='#a'/>\
         <clipPath id='c'><circle r='5'/></clipPath></defs><g clip-path='url(#c)'><rect fill=\"url('#b') red\" width='9' height='9'/></g>",
    );
    assert!(
        out.contains("xlink:href=\"#a\"")
            && out.contains("fill=\"url(#b)\"")
            && out.contains("clip-path=\"url(#c)\"")
    );
    assert!(!out.contains("red\" width"));
}

#[test]
fn a_ring_of_gradients_is_found_however_the_names_are_written() {
    let ring = |a: &str, b: &str| {
        bad(&format!("<defs><linearGradient {a} href='#b'/><linearGradient {b} href='#a'/></defs>"))
    };
    for a in ["id='a'", "id=' a '", "style='id:a'", "id='x' style='id:a'"] {
        let got = ring(a, "id='b'");
        assert!(got.contains("round in a ring"), "{a}: {got}");
    }
    let twice = bad("<linearGradient id='a' href='#b'/><linearGradient id='a' href='#c'/>");
    assert!(twice.contains("two gradients have the name a"), "{twice}");
}

#[test]
fn an_element_full_of_settings_is_refused_soon() {
    let many: String = (0..90_000).map(|i| format!(" a{i:x}=''")).collect();
    let now = std::time::Instant::now();
    let e = drawing(format!("<svg width='1' height='1'><g{many}/></svg>").as_bytes()).unwrap_err();
    assert!(format!("{e:?}").contains("at most 200 settings"), "{e:?}");
    assert!(now.elapsed().as_secs() < 2);
}

#[test]
fn nothing_that_acts_or_reaches_out_gets_through() {
    for (inner, why) in [
        ("<script>alert(1)</script>", "<script> is not allowed"),
        ("<metadata><script/></metadata>", "<script> is not allowed"),
        ("<metadata><h:SCRIPT/></metadata>", "not allowed"),
        ("<g onload='x()'/>", "onload is not allowed"),
        ("<title OnClick='x()'/>", "OnClick is not allowed"),
        ("<foreignObject/>", "not allowed"),
        ("<image href='file:///c:/x.png'/>", "<image> is not supported"),
        ("<use href='#a'/>", "<use> is not supported"),
        ("<text>a</text>", "Turn the letters into paths"),
        ("<style>*{fill:red}</style>", "Plain SVG"),
        ("<animate/>", "stands still"),
        ("<svg/>", "Only one"),
        ("<filter id='a'/>", "<filter> is not supported"),
        ("<g filter='url(#a)'/>", "filter is not supported"),
        ("<path stroke-dasharray='1 2'/>", "stroke-dasharray is not supported"),
        ("<rect fill='url(http://a.example/b)'/>", "outside of the drawing"),
        ("<rect style='fill:url(//a.example/b#c)'/>", "outside of the drawing"),
        ("<linearGradient href='http://a.example/#a'/>", "cannot refer to"),
        ("<g href='#a'/>", "cannot refer to"),
        ("<rect fill='&#x22;'/>", "fill cannot be"),
        ("<![CDATA[a]]>", "no DOCTYPE, ENTITY or CDATA"),
        ("<?php ?>", "not allowed"),
    ] {
        let got = bad(inner);
        assert!(got.contains(why), "{inner}: {got}");
    }
    let ring = "<linearGradient id='a' href='#b'/><linearGradient id='b' href='#a'/>";
    assert!(bad(ring).contains("ring"));
    let nested = "<clipPath id='a'><path clip-path='url(#a)' d=''/></clipPath>";
    assert!(bad(nested).contains("inside a <clipPath>"));
}

#[test]
fn a_doctype_is_refused_with_its_line() {
    let src = "<?xml version='1.0'?>\n\n<!DOCTYPE svg [<!ENTITY a 'b'>]>\n<svg viewBox='0 0 1 1'/>";
    let p = drawing(src.as_bytes()).unwrap_err();
    assert!(p.line == 3 && p.message.contains("DOCTYPE"), "{p}");
}

#[test]
fn a_file_that_is_broken_or_nothing_at_all_is_told() {
    for src in [
        "",
        "hello",
        "<html></html>",
        "<svg viewBox='0 0 1 1'>",
        "<svg viewBox='0 0 1 1'/><svg viewBox='0 0 1 1'/>",
        "<svg/>",
        "<svg viewBox='0 0 0 5'/>",
        "<svg viewBox='0 0 nan 5'/>",
        "<svg viewBox='0 0 1 1'></g></svg>",
        "<svg viewBox='0 0 1 1'/>x",
        "<svg viewBox='0 0 1 1' viewBox='0 0 1 1'/>",
        "<svg viewBox=0/>",
        "<svg viewBox='0",
        "<",
        "<svg",
        "<!--",
        "<?xml ",
        "</svg>",
        "<svg viewBox='0 0 1 1'><g",
    ] {
        assert!(drawing(src.as_bytes()).is_err(), "{src}");
    }
    assert!(drawing(&[0xff, 0xfe, 0, 60]).is_err());
}

#[test]
fn a_drawing_cannot_be_endless() {
    assert!(bad(&"<g/>".repeat(MOST_ELEMENTS)).contains("more than"));
    assert!(bad(&"<g>".repeat(DEEPEST)).contains("deep"));
    good(&format!("{}{}", "<g>".repeat(DEEPEST - 1), "</g>".repeat(DEEPEST - 1)));
    let cut = "<g clip-path='url(#a)'/>";
    assert!(bad(&cut.repeat(MOST_CUTS + 1)).contains("times"));
    assert!(drawing(&vec![b' '; MOST_DRAWING + 1]).unwrap_err().message.contains("larger than 1024 KB"));
    // Many shapes that are only notes count as well.
    assert!(bad(&format!("<metadata>{}</metadata>", "<a/>".repeat(MOST_ELEMENTS))).contains("more than"));
}

#[test]
fn only_a_name_that_ends_so_is_a_drawing() {
    assert!(is_drawing("a.svg") && is_drawing("A.SVG"));
    assert!(!is_drawing(".svg") && !is_drawing("svg") && !is_drawing("a.svg.png"));
}
