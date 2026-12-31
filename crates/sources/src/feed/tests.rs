use super::*;

fn read(feed: &str) -> Result<Found, String> {
    take(&Url::parse("https://news.example.org/feeds/all.xml").unwrap(), feed.as_bytes())
}
fn get<'a>(all: &'a Facts, name: &str) -> &'a str {
    match &all.iter().find(|f| f.0 == name).unwrap().1 {
        Fact::Text(t) => t,
        Fact::Nothing => "",
        other => panic!("{other:?}"),
    }
}
/// Title, text, link and picture of each entry.
fn said(f: &Found) -> Vec<[&str; 4]> {
    f.list.iter().map(|e| ["title", "text", "link", "picture"].map(|n| get(e, n))).collect()
}

#[test]
fn a_long_name_of_a_space_does_not_make_it_slow() {
    let feed =
        format!("<rss xmlns='{}'><channel>{}</channel></rss>", "/".repeat(400_000), "<item/>".repeat(70_000));
    let now = std::time::Instant::now();
    let _ = read(&feed);
    assert!(now.elapsed().as_secs() < 3, "{:?}", now.elapsed());
}

#[test]
fn rss_is_read() {
    let f = read(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/" xmlns:atom="http://www.w3.org/2005/Atom">
<channel><title>The &amp;amp; News</title><atom:link href="https://news.example.org/feeds/all.xml" rel="self"/>
<link>https://news.example.org/</link><image><title>Logo</title><url>x</url></image>
<item><title><![CDATA[Boats &amp; <b>trains</b>]]></title><description>&lt;p&gt;They &lt;i&gt;run&lt;/i&gt; again.&lt;/p&gt;&lt;img src="https://spy.example/1"&gt;</description>
<link>https://news.example.org/a?x=1&amp;y=2</link><guid isPermaLink="false">a-1</guid>
<pubDate>Wed, 30 Dec 2026 12:00:00 GMT</pubDate><media:thumbnail url="https://i.example.org/a.jpg" width="240"/></item>
<item><description>No title here</description><guid>https://news.example.org/b</guid>
<enclosure url="/b.png" type="image/png" length="1"/></item>
<item><title>Plain</title><link>http://news.example.org/c</link><enclosure url="c.mp3" type="audio/mpeg"/></item>
</channel></rss>"#,
    )
    .unwrap();
    assert_eq!(get(&f.values, "title"), "The & News");
    assert_eq!(
        said(&f),
        [
            [
                "Boats & trains",
                "They run again.",
                "https://news.example.org/a?x=1&y=2",
                "https://i.example.org/a.jpg"
            ],
            ["No title here", "", "https://news.example.org/b", "https://news.example.org/b.png"],
            // Without https it is no link.
            ["Plain", "", "", ""],
        ]
    );
    let names: Vec<_> = f.list[0].iter().map(|f| &f.0[..]).collect();
    assert_eq!(names, ["id", "title", "text", "when", "link", "picture"]);
    assert_eq!((get(&f.list[0], "id"), get(&f.list[0], "when").len()), ("a-1", 19));
    assert_eq!(get(&f.list[1], "when"), "");
}

#[test]
fn atom_is_read() {
    let f = read(
        r#"<feed xmlns="http://www.w3.org/2005/Atom"><title type="html">A &amp;lt;blog&gt;</title>
<link rel="self" href="https://x.example/"/><entry><title>1 &lt; 2 &lt;b&gt;</title><id>urn:1</id>
<link rel="edit" href="/edit/1"/><link href="../posts/1"/><updated>2026-12-30T10:00:00Z</updated>
<published>2026-12-29T10:00:00Z</published>
<content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><p>Hello <b>you</b></p><p>there</p></div></content></entry>
<entry><title type="html">&lt;b&gt;Bold&lt;/b&gt;</title><id>urn:1</id><summary>Short</summary><content type="html">Long</content>
<link rel="enclosure" type="image/jpeg" href="https://i.example.org/2.jpg"/></entry></feed>"#,
    )
    .unwrap();
    assert_eq!(get(&f.values, "title"), "A <blog>");
    assert_eq!(
        said(&f),
        [
            ["1 < 2 <b>", "Hello you there", "https://news.example.org/posts/1", ""],
            ["Bold", "Short", "", "https://i.example.org/2.jpg"],
        ]
    );
    assert!(
        get(&f.list[0], "when").starts_with("2026-12-29")
            || get(&f.list[0], "when").starts_with("2026-12-30T0")
    );
    // Two entries with the same name stay two.
    assert_eq!([get(&f.list[0], "id"), get(&f.list[1], "id")], ["urn:1", "urn:1 2"]);
}

#[test]
fn rdf_is_read() {
    let f = read(
        r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/"
 xmlns:dc="http://purl.org/dc/elements/1.1/"><channel rdf:about="x"><title>Old</title><items/></channel>
<item rdf:about="y"><title>One</title><link>https://a.example/1</link><dc:date>2026-12-30</dc:date></item>
<item><title>Two</title></item></rdf:RDF>"#,
    )
    .unwrap();
    assert_eq!((get(&f.values, "title"), get(&f.list[0], "when")), ("Old", "2026-12-30"));
    assert_eq!(said(&f), [["One", "", "https://a.example/1", ""], ["Two", "", "", ""]]);
}

#[test]
fn a_link_leads_only_to_a_page_on_the_internet() {
    for bad in [
        "javascript:alert(1)",
        "file:///C:/Windows/System32/calc.exe",
        "ms-settings:",
        "http://a.example/",
        "https://192.168.1.1:443/reboot",
        "https://localhost:8080/",
        "https://me@a.example/",
        "//localhost:80/x",
        r"\\server\share",
        "https://router.local/",
        "https://a.example/&quot;&gt;",
        "data:text/html,x",
    ] {
        let f =
            read(&format!("<rss><channel><item><title>x</title><link>{bad}</link></item></channel></rss>"))
                .unwrap();
        assert_eq!(get(&f.list[0], "link"), "", "{bad}");
    }
}

#[test]
fn what_is_no_feed_says_so() {
    for (bad, why) in [
        ("<!DOCTYPE html><html><head></head></html>", "a page and not to its feed"),
        ("<!doctype html><html lang=en><p>x</html>", "not a feed"),
        ("{\"a\": 1}", "not a feed"),
        ("", "not a feed"),
        ("<opml/>", "not a feed of RSS or Atom"),
        ("<rss/>", "empty"),
        ("<rss><channel><item><title>x</title>", "in the middle"),
        ("<!DOCTYPE rss [<!ENTITY a SYSTEM 'file:///c:/x'>]><rss/>", "rules of its own"),
    ] {
        let e = read(bad).expect_err(bad);
        assert!(e.contains(why), "{bad}: {e}");
    }
}

#[test]
fn nothing_gets_longer_than_it_may() {
    let long = "word ".repeat(2000);
    let item =
        format!("<item><title>{long}</title><description>{long}</description><guid>{long}</guid></item>");
    let f = read(&format!("<rss><channel><title>{long}</title>{}</channel></rss>", item.repeat(40))).unwrap();
    assert_eq!(f.list.len(), 40);
    for (name, most) in [("title", LONGEST_TITLE), ("text", LONGEST_TEXT), ("id", LONGEST_ID + 3)] {
        assert!(f.list.iter().all(|e| (1..=most).contains(&get(e, name).chars().count())), "{name}");
    }
    let many = "<item><title>x</title></item>".repeat(MOST + 5);
    let f = read(&format!("<rss><channel>{many}</channel></rss>")).unwrap();
    assert_eq!((f.list.len(), get(&f.list[MOST - 1], "id")), (MOST, "x 500"));
}

#[test]
fn hostile_feeds_end_soon() {
    let start = std::time::Instant::now();
    let fill = |piece: &str| piece.repeat(900_000 / piece.len());
    for inner in [
        fill("&"),
        fill("&lt;"),
        fill("&#60;a"),
        fill("<a/>"),
        fill("<item/>"),
        fill("<item><title/></item>"),
        fill("<a x='&'>"),
        fill("]]>"),
        fill("<![CDATA[<]]>"),
        fill("<!---->"),
        fill("&lt;script&gt;"),
        fill("<item><guid>1</guid></item>"),
    ] {
        _ = read(&format!("<rss><channel><item><title>{inner}</title></item>{inner}</channel></rss>"));
    }
    assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());
}
