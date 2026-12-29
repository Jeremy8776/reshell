use super::*;
use crate::Span;

const LONDON: &str = "BEGIN:VTIMEZONE\r\nTZID:Europe/London\r\nBEGIN:DAYLIGHT\r\nTZOFFSETFROM:+0000\r\nTZOFFSETTO:+0100\r\n\
    DTSTART:19700329T010000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\r\nEND:DAYLIGHT\r\nBEGIN:STANDARD\r\nTZOFFSETFROM:+0100\r\n\
    TZOFFSETTO:+0000\r\nDTSTART:19701025T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";

fn book(inner: &str) -> Book {
    let text = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{LONDON}{}\r\nEND:VCALENDAR\r\n",
        inner.replace('\n', "\r\n")
    );
    read(&text).unwrap()
}
fn event(lines: &str) -> Book {
    book(&format!("BEGIN:VEVENT\nUID:a\nSUMMARY:Boat\n{lines}\nEND:VEVENT"))
}
fn day(s: &str) -> Day {
    Day::parse(s).unwrap()
}
/// A computer that is always so many hours before UTC.
fn ahead(hours: i64) -> impl Fn(i64) -> (Day, u16) {
    move |t| {
        let t = t + hours * 3600;
        (Day(t.div_euclid(86_400) as i32), (t.rem_euclid(86_400) / 60) as u16)
    }
}
fn all(b: &Book, from: &str, to: &str, hours: i64) -> Vec<Item> {
    let kinds = Kind::ALL.map(|k| k.1).to_vec();
    let span = Span { kinds, from: day(from), to: day(to), today: day("2027-01-03"), undated: true };
    let mut out = b.within(&span, &ahead(hours));
    out.sort_by(Item::order);
    out
}
/// Day, time, last day and end of each.
fn times(b: &Book, from: &str, to: &str, hours: i64) -> Vec<String> {
    let clock = |t: Option<u16>| t.map_or("-".into(), |t| format!("{:02}:{:02}", t / 60, t % 60));
    let one =
        |i: Item| format!("{} {} {} {}", i.day.unwrap(), clock(i.time), i.last.unwrap(), clock(i.until));
    all(b, from, to, hours).into_iter().map(one).collect()
}

#[test]
fn days_and_times_of_one_event() {
    let january = |lines: &str, hours| times(&event(lines), "2027-01-01", "2027-01-31", hours).join("|");
    for (lines, hours, want) in [
        ("DTSTART;VALUE=DATE:20270103", 5, "2027-01-03 - 2027-01-03 -"),
        ("DTSTART;VALUE=DATE:20270103\nDTEND;VALUE=DATE:20270104", 5, "2027-01-03 - 2027-01-03 -"),
        ("DTSTART;VALUE=DATE:20270103\nDTEND;VALUE=DATE:20270106", 5, "2027-01-03 - 2027-01-05 -"),
        ("DTSTART;VALUE=DATE:20270103\nDURATION:P1W", 5, "2027-01-03 - 2027-01-09 -"),
        ("DTSTART:20270103T143000Z\nDTEND:20270103T160000Z", 0, "2027-01-03 14:30 2027-01-03 16:00"),
        ("DTSTART:20270103T143000Z\nDURATION:PT1H30M", -15, "2027-01-02 23:30 2027-01-03 01:00"),
        ("DTSTART:20270103T220000\nDTEND:20270104T000000", 5, "2027-01-03 22:00 2027-01-03 00:00"),
        ("DTSTART;TZID=Europe/London:20270103T143000", 1, "2027-01-03 15:30 2027-01-03 -"),
        ("DTSTART;TZID=Nowhere/Known:20270103T143000", 1, "2027-01-03 14:30 2027-01-03 -"),
        // It began the year before, and goes on.
        ("DTSTART;VALUE=DATE:20261201\nDTEND;VALUE=DATE:20270103", 0, "2026-12-01 - 2027-01-02 -"),
    ] {
        assert_eq!(january(lines, hours), want, "{lines}");
    }
    assert!(times(&event("DTSTART:20270103T143000Z"), "2027-02-01", "2027-02-02", 0).is_empty());
}

#[test]
fn what_happens_again_keeps_its_time_when_the_clocks_change() {
    let b = event(
        "DTSTART;TZID=Europe/London:20270322T090000\nDTEND;TZID=Europe/London:20270322T093000\nRRULE:FREQ=WEEKLY",
    );
    // On a computer that has UTC all year.
    assert_eq!(
        times(&b, "2027-03-20", "2027-04-01", 0),
        ["2027-03-22 09:00 2027-03-22 09:30", "2027-03-29 08:00 2027-03-29 08:30"]
    );
    let ids: Vec<String> = all(&b, "2027-03-20", "2027-04-01", 0).into_iter().map(|i| i.id).collect();
    assert_ne!(ids[0], ids[1]);
    assert_eq!(ids[1], all(&b, "2027-03-29", "2027-03-29", 0)[0].id, "whatever is asked, it has the same id");
    // The end is a moment in UTC, just before the third one.
    let b = event("DTSTART;TZID=Europe/London:20270405T090000\nRRULE:FREQ=WEEKLY;UNTIL=20270419T075959Z");
    assert_eq!(times(&b, "2027-04-01", "2027-05-01", 0).len(), 2);
}

#[test]
fn days_are_left_out_added_and_moved() {
    let b = event(
        "DTSTART;TZID=Europe/London:20270104T100000\nRRULE:FREQ=DAILY;COUNT=5\nEXDATE;TZID=Europe/London:20270105T100000\n\
         EXDATE;VALUE=DATE:20270106\nRDATE;TZID=Europe/London:20270120T110000,20270121T110000",
    );
    let days: Vec<String> =
        times(&b, "2027-01-01", "2027-01-31", 0).iter().map(|t| t[8..16].into()).collect();
    assert_eq!(days, ["04 10:00", "07 10:00", "08 10:00", "20 11:00", "21 11:00"]);

    let b = book(
        "BEGIN:VEVENT\nUID:a\nRECURRENCE-ID:20270105T100000Z\nSUMMARY:Moved\nDTSTART:20270105T170000Z\nEND:VEVENT\n\
         BEGIN:VEVENT\nUID:a\nSUMMARY:Class\nDTSTART:20270104T100000Z\nRRULE:FREQ=DAILY;COUNT=4\nEND:VEVENT\n\
         BEGIN:VEVENT\nUID:a\nRECURRENCE-ID:20270106T100000Z\nSTATUS:CANCELLED\nDTSTART:20270106T100000Z\nEND:VEVENT\n\
         BEGIN:VEVENT\nUID:b\nSUMMARY:Off\nSTATUS:CANCELLED\nDTSTART:20270104T100000Z\nEND:VEVENT",
    );
    let got: Vec<_> = all(&b, "2027-01-01", "2027-01-31", 0)
        .into_iter()
        .map(|i| (i.title, i.day.unwrap().parts().2))
        .collect();
    assert_eq!(got, [("Class".into(), 4), ("Moved".into(), 5), ("Class".into(), 7)]);
}

#[test]
fn a_day_that_is_added_twice_is_there_once() {
    let days = |lines: &str| {
        let all = times(&event(lines), "2027-01-01", "2027-01-31", 0);
        all.iter().map(|t| t[8..16].trim().to_string()).collect::<Vec<_>>()
    };
    // The first one, one of the rule, one that is new and the same again, once in UTC.
    let got = days(
        "DTSTART;TZID=Europe/London:20270104T100000\nRRULE:FREQ=DAILY;COUNT=2\n\
         RDATE;TZID=Europe/London:20270104T100000,20270105T100000,20270120T110000\nRDATE:20270120T110000Z",
    );
    assert_eq!(got, ["04 10:00", "05 10:00", "20 11:00"]);
    let whole = event("DTSTART;VALUE=DATE:20270104\nRDATE;VALUE=DATE:20270104,20270106,20270106");
    assert_eq!(all(&whole, "2027-01-01", "2027-01-31", 0).len(), 2);
    // Two times on one day are two.
    assert_eq!(days("DTSTART:20270104T100000Z\nRDATE:20270104T150000Z"), ["04 10:00", "04 15:00"]);
}

#[test]
fn a_day_added_after_the_end_of_a_rule_counts() {
    let on = |rule: &str, added: &str| {
        let b = event(&format!("DTSTART:20270104T100000Z\nRRULE:{rule}\nRDATE:{added}"));
        times(&b, "2027-01-01", "2027-01-31", 0).iter().map(|t| t[8..16].to_string()).collect::<Vec<_>>()
    };
    for end in ["UNTIL=20270105T100000Z", "UNTIL=20270105", "COUNT=2"] {
        let rule = format!("FREQ=DAILY;{end}");
        assert_eq!(on(&rule, "20270120T100000Z"), ["04 10:00", "05 10:00", "20 10:00"], "{end}");
    }
    // The rule ends a second before the time on the 6th. When that very time is added, it is there.
    let early = "FREQ=DAILY;UNTIL=20270106T095959Z";
    assert_eq!(on(early, "20270120T100000Z"), ["04 10:00", "05 10:00", "20 10:00"]);
    assert_eq!(on(early, "20270106T100000Z"), ["04 10:00", "05 10:00", "06 10:00"]);
}

#[test]
fn tasks_and_notes() {
    let b = book(
        "BEGIN:VTODO\nUID:1\nSUMMARY:Paint\nDUE;VALUE=DATE:20270101\nEND:VTODO\n\
         BEGIN:VTODO\nUID:2\nSUMMARY:Sand\nDUE;VALUE=DATE:20270101\nSTATUS:COMPLETED\nEND:VTODO\n\
         BEGIN:VTODO\nUID:3\nSUMMARY:Someday\nEND:VTODO\n\
         BEGIN:VJOURNAL\nUID:4\nDTSTART;VALUE=DATE:20270103\nDESCRIPTION:The lake\\nwas calm\nEND:VJOURNAL",
    );
    let titles = |from, to| all(&b, from, to, 0).into_iter().map(|i| i.title).collect::<Vec<_>>();
    // Today is the 3rd. What is not done comes along, and what is done stays where it was.
    assert_eq!(titles("2027-01-03", "2027-01-03"), ["Paint", "The lake", "Someday"]);
    assert_eq!(titles("2027-01-01", "2027-01-01"), ["Paint", "Sand", "Someday"]);
    assert_eq!(titles("2027-01-04", "2027-01-04"), ["Someday"]);
    let span = Span {
        kinds: vec![Kind::Task],
        from: day("2027-01-01"),
        to: day("2027-01-09"),
        today: day("2027-01-03"),
        undated: false,
    };
    let got = b.within(&span, &ahead(0));
    assert_eq!(
        got.iter().map(|i| (span.late(i), i.done)).collect::<Vec<_>>(),
        [(true, false), (false, true)]
    );
}

#[test]
fn what_makes_no_sense_is_left_out_and_counted() {
    assert!(read("<html>").is_err() && read("").is_err());
    let b = book(
        "BEGIN:VEVENT\nSUMMARY:x\nDTSTART:soon\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART:20270103\nRRULE:FREQ=HOURLY\nEND:VEVENT",
    );
    assert_eq!((b.entries.len(), b.left, b.why.as_deref()), (1, 1, Some("an event has no day")));
    assert_eq!(all(&b, "2027-01-01", "2027-01-31", 0)[0].title, "Untitled");
    for (v, want) in [
        ("P1DT2H30M", Some(1590)),
        ("PT45M", Some(45)),
        ("P2W", Some(20_160)),
        ("-PT1H", None),
        ("PT", Some(0)),
        ("P9999999999D", None),
    ] {
        assert_eq!(duration(v), want, "{v}");
    }
    for bad in ["20270103T", "20270103T2500", "20270103T10é0", "2027", "20270103 100000"] {
        assert_eq!(moment(bad), None, "{bad}");
    }
}

#[test]
fn a_file_made_to_do_harm_ends_soon() {
    let start = std::time::Instant::now();
    let one = "BEGIN:VEVENT\nDTSTART:19000101\nRRULE:FREQ=YEARLY;BYDAY=MO,TU;BYSETPOS=366;COUNT=4000000000\nEND:VEVENT\n";
    let b = book(&one.repeat(20_500));
    assert_eq!((b.entries.len(), b.left), (MOST, 1));
    let daily = "BEGIN:VEVENT\nDTSTART:19000101\nDTEND:99990101\nRRULE:FREQ=DAILY\nEND:VEVENT\n";
    let long = book(&daily.repeat(2000));
    assert_eq!(all(&long, "2027-01-01", "2027-02-11", 0).len(), 5000);
    assert!(start.elapsed().as_secs() < 30, "{:?}", start.elapsed());
}
