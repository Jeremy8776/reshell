//! The buttons of a notification, read from the way its program has made it.
//!
//! Left out are those that would not do from outside what they do in Windows: the ones in the menu of a notification, the ones
//! that Windows itself answers, such as "Snooze", and the ones that send what was typed or chosen beside them.
use windows::Data::Xml::Dom::{XmlDocument, XmlElement};
use windows::core::{HSTRING, Interface, Result, h};

/// Windows shows no more.
pub const MOST_BUTTONS: usize = 5;
const LONGEST_WORD: usize = 60;

/// What a press does.
#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    /// The program is told this.
    Tell(String),
    /// This address is opened.
    Open(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToastButton {
    pub word: String,
    pub way: Way,
    /// Its program changes the notification after the press, so it is not taken away.
    pub stays: bool,
}

/// What a program has put into a notification for the person to answer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answers {
    pub buttons: Vec<ToastButton>,
    /// What stands in its fields until somebody changes it. A program gets it with every press.
    pub fields: Vec<(String, String)>,
}

pub fn answers(xml: &str) -> Answers {
    read(xml).unwrap_or_default()
}

/// What a click on the notification itself does, and not on one of its buttons.
pub fn body(xml: &str) -> Option<Way> {
    let toast = document(xml).and_then(|x| x.DocumentElement()).ok()?;
    let said = |name: &HSTRING| toast.GetAttribute(name).unwrap_or_default().to_string();
    let is_toast = toast.NodeName().is_ok_and(|n| n == *h!("toast"));
    is_toast.then(|| way(&said(h!("activationType")), said(h!("launch")))).flatten()
}

fn document(xml: &str) -> Result<XmlDocument> {
    let x = XmlDocument::new()?;
    x.LoadXml(&HSTRING::from(xml.trim_start_matches('\u{feff}')))?;
    Ok(x)
}

fn way(kind: &str, what: String) -> Option<Way> {
    match kind {
        "" | "foreground" | "background" => Some(Way::Tell(what)),
        "protocol" => Some(Way::Open(what)),
        _ => None,
    }
}

fn read(xml: &str) -> Result<Answers> {
    let x = document(xml)?;
    let all = |path: &HSTRING| -> Result<Vec<XmlElement>> {
        Ok(x.SelectNodes(path)?.into_iter().filter_map(|n| n.cast().ok()).collect())
    };
    let said = |e: &XmlElement, name: &HSTRING| e.GetAttribute(name).unwrap_or_default().to_string();
    let buttons = all(h!("/toast/actions/action"))?.into_iter().filter_map(|e| {
        let e = &e;
        if !said(e, h!("placement")).is_empty() || !said(e, h!("hint-inputId")).is_empty() {
            return None;
        }
        let way = way(&said(e, h!("activationType")), said(e, h!("arguments")))?;
        let word = crate::notices::plain(&said(e, h!("content")).replace('\n', " "), LONGEST_WORD);
        let stays = said(e, h!("afterActivationBehavior")).eq_ignore_ascii_case("pendingUpdate");
        // One with nothing but a picture cannot be named here.
        (!word.is_empty()).then_some(ToastButton { word, way, stays })
    });
    let fields = all(h!("/toast/actions/input"))?;
    let fields = fields.iter().map(|e| (said(e, h!("id")), said(e, h!("defaultInput"))));
    Ok(Answers { buttons: buttons.take(MOST_BUTTONS).collect(), fields: fields.collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toast(inside: &str) -> String {
        format!(
            "<toast><visual><binding template='ToastGeneric'/></visual><actions>{inside}</actions></toast>"
        )
    }

    #[test]
    fn only_buttons_that_can_be_pressed_from_outside_are_there() {
        let a = answers(&toast(
            "<input id='when' type='selection' defaultInput='5'><selection id='5' content='Five'/></input>\
             <input id='words' type='text'/>\
             <action content='Allow &amp; go' arguments='yes=1&amp;id=2'/>\
             <action content='Look' activationType='protocol' arguments='shot:open'/>\
             <action content='Later' activationType='background' afterActivationBehavior='pendingUpdate' arguments='l'/>\
             <action content='Settings' placement='contextMenu' arguments='s'/>\
             <action content='Snooze' activationType='system' arguments='snooze'/>\
             <action content='Send' hint-inputId='words' arguments='send'/>\
             <action content='' arguments='picture'/>",
        ));
        let words: Vec<_> = a.buttons.iter().map(|b| (&b.word[..], b.way.clone(), b.stays)).collect();
        let tell = |t: &str| Way::Tell(t.into());
        assert_eq!(
            words,
            [
                ("Allow & go", tell("yes=1&id=2"), false),
                ("Look", Way::Open("shot:open".into()), false),
                ("Later", tell("l"), true)
            ]
        );
        assert_eq!(a.fields, [("when".into(), "5".into()), ("words".into(), String::new())]);
    }

    #[test]
    fn a_click_on_the_notification_itself_has_a_way_too() {
        let of =
            |with: &str| body(&format!("<toast {with}><actions><action arguments='no'/></actions></toast>"));
        let tell = |t: &str| Some(Way::Tell(t.into()));
        assert_eq!(of("launch='letter=7&amp;x=1'"), tell("letter=7&x=1"));
        assert_eq!(of(""), tell(""), "Windows tells its program that as well");
        assert_eq!(of("activationType='protocol' launch='mail:7'"), Some(Way::Open("mail:7".into())));
        assert_eq!(of("activationType='system' launch='x'"), None);
        assert_eq!([body(""), body("no xml"), body("<other launch='x'/>")], [None, None, None]);
    }

    #[test]
    fn whatever_is_wrong_has_no_buttons() {
        for wrong in
            ["", "<toast>", "no xml", "<toast/>", "<other><actions><action content='a'/></actions></other>"]
        {
            assert_eq!(answers(wrong), Answers::default(), "{wrong}");
        }
        // Nothing is read from elsewhere because a notification says so.
        let outside = "<!DOCTYPE toast [<!ENTITY e SYSTEM 'file:///C:/Windows/win.ini'>]>";
        assert_eq!(
            answers(&format!("{outside}{}", toast("<action content='&e;' arguments=''/>"))),
            Answers::default()
        );
    }
}
