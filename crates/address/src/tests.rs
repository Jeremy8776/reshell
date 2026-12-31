use super::*;

fn host(s: &str) -> Host {
    Host::parse(s).unwrap_or_else(|e| panic!("{e}"))
}
fn url(s: &str) -> Url {
    Url::parse(s).unwrap_or_else(|e| panic!("{s}: {e}"))
}

#[test]
fn a_host_is_written_in_one_way() {
    for s in ["api.open-meteo.com", "a.b", "xn--bcher-kva.example", "api.x.org:8443", "localhost:8085"] {
        assert_eq!(host(s).to_string(), s);
    }
    assert_eq!(host("a.b:443"), host("a.b"));
    assert_eq!(host("192.168.1.5:80").to_string(), "192.168.1.5:80");
    assert_eq!(host("localhost:443").to_string(), "localhost:443");
    for (bad, why) in [
        ("", "between its points"),
        ("https://a.b", "only its name"),
        ("a.b/c", "only its name"),
        ("me@a.b", "only its name"),
        ("A.b", "small letters"),
        ("a..b", "between"),
        ("a.b.", "between"),
        ("-a.b", "between"),
        ("a_b.c", "between"),
        ("*.b.c", "between"),
        ("bücher.de", "between"),
        ("a.b\u{202e}", "between"),
        ("a.b:0", "port"),
        ("a.b:+80", "port"),
        ("a.b:70000", "port"),
        ("a.b:1:2", "port"),
        ("[::1]:80", "port"),
        ("localhost", "need their port"),
        ("192.168.1.5", "need their port"),
        ("8.8.8.8:80", "only for devices at home"),
        ("169.254.169.254:80", "only for devices at home"),
        ("0.0.0.0:80", "only for devices at home"),
        ("printer:80", "full name"),
        ("2130706433:80", "full name"),
        ("127.1:80", "full name"),
        ("0x7f.1:80", "full name"),
        ("0177.0.0.01:80", "full name"),
        ("nas.local:80", "number and port"),
        ("x.localhost:80", "number and port"),
        ("router.lan", "number and port"),
    ] {
        let e = Host::parse(bad).unwrap_err();
        assert!(e.contains(why), "{bad}: {e}");
    }
}

#[test]
fn a_public_name_never_leads_home() {
    let ip = |s: &str| s.parse::<IpAddr>().unwrap();
    let out = host("api.example.org");
    for yes in ["93.184.216.34", "1.1.1.1", "172.32.0.1", "2606:4700::1111", "2002:0808:0808::1"] {
        assert!(out.connects(ip(yes)), "{yes}");
    }
    for no in [
        "127.0.0.1",
        "10.0.0.1",
        "172.16.0.1",
        "172.31.255.255",
        "192.168.1.1",
        "169.254.169.254",
        "100.64.0.1",
        "0.0.0.0",
        "224.0.0.1",
        "255.255.255.255",
        "::1",
        "::",
        "fe80::1",
        "fc00::1",
        "fd12::1",
        "ff02::1",
        "::ffff:192.168.1.1",
        "::ffff:8.8.8.8",
        "::192.168.1.1",
        "64:ff9b::c0a8:0101",
        "2002:c0a8:0101::1",
        "2001:db8::1",
        "2001:0:1::1",
    ] {
        assert!(!out.connects(ip(no)), "{no}");
    }
    let here = host("localhost:80");
    // A name on the internet that looks like it.
    let far = Host::parse("127.example.com").unwrap();
    assert!(!far.this_computer() && !far.home() && !far.connects(ip("127.0.0.1")));
    assert!(Url::parse("http://127.example.com/").is_err(), "nothing goes there without encryption");
    assert!(here.connects(ip("127.0.0.1")) && here.connects(ip("::1")));
    assert!(!here.connects(ip("192.168.1.1")) && !here.connects(ip("1.1.1.1")));
    let nas = host("192.168.1.5:80");
    assert!(nas.connects(ip("192.168.1.5")));
    assert!(!nas.connects(ip("192.168.1.6")) && !nas.connects(ip("127.0.0.1")));
}

#[test]
fn an_address_is_taken_apart() {
    let u = url("HTTPS://Api.Example.org/a/b?c=1,2&d=é#top");
    assert_eq!(
        (u.https, u.host.to_string(), u.path()),
        (true, "api.example.org".into(), "/a/b?c=1,2&d=%C3%A9")
    );
    assert_eq!(u.whole(), "https://api.example.org/a/b?c=1,2&d=%C3%A9#top");
    assert_eq!(url("https://a.b?x").path(), "/?x");
    assert_eq!(url("https://a.b").whole(), "https://a.b/");
    assert_eq!(url("http://192.168.1.5/x").host, host("192.168.1.5:80"));
    assert_eq!(url("http://localhost:8085/data.json").whole(), "http://localhost:8085/data.json");
    for bad in [
        "",
        "a.b/c",
        "ftp://a.b/",
        "file:///C:/x",
        "javascript:alert(1)",
        "http://a.b/",
        "https:///x",
        "https://me:pass@a.b/",
        "https://a.b@evil.example/",
        "https://a.b\\@evil.example/",
        "https://a.b/ x",
        "https://a.b/\r\nX: y",
        "https://a.b/\"x",
        "https://a.b:99999/",
        "https://127.1/",
        "https://8.8.8.8/",
        "é",
        "httpé://a.b",
    ] {
        assert!(Url::parse(bad).is_err(), "{bad}");
    }
    assert!(Url::parse(&format!("https://a.b/{}", "x".repeat(LONGEST))).is_err());
}

#[test]
fn an_address_is_not_told() {
    let u = url("https://a.b/x?key=hunter2");
    assert_eq!(format!("{u:?}"), "an address at a.b");
    assert!(!Url::parse("https://a.b/hunter2 x").unwrap_err().contains("hunter2"));
    assert!(!Url::parse("https://hunter2@a.b/").unwrap_err().contains("hunter2"));
}

#[test]
fn being_sent_on() {
    let u = url("https://a.b/one/two?q=1");
    let to = |s: &str| u.join(s).map(|u| u.whole());
    assert_eq!(to("https://c.d/x").as_deref(), Ok("https://c.d/x"));
    assert_eq!(to("//c.d/x").as_deref(), Ok("https://c.d/x"));
    assert_eq!(to("/x").as_deref(), Ok("https://a.b/x"));
    assert_eq!(to("x?y=../z").as_deref(), Ok("https://a.b/one/x?y=../z"));
    assert_eq!(to("../x/./y/..").as_deref(), Ok("https://a.b/x/"));
    assert_eq!(to("../../../x").as_deref(), Ok("https://a.b/x"));
    assert_eq!(to("?r=2").as_deref(), Ok("https://a.b/one/two?r=2"));
    for bad in ["http://a.b/", "file:///x", "mailto:x@y.z", "https://user@c.d/"] {
        assert!(u.join(bad).is_err(), "{bad}");
    }
    // Devices at home are not better than others: whoever asks looks whether they are allowed.
    assert_eq!(to("http://192.168.1.1/x").as_deref(), Ok("http://192.168.1.1/x"));
}

#[test]
fn a_text_is_only_a_text() {
    assert_eq!(escaped("51.5"), "51.5");
    assert_eq!(escaped("a b&c=d/../é#?%"), "a%20b%26c%3Dd%2F..%2F%C3%A9%23%3F%25");
}
