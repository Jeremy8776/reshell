//! Makes a sentence for people, and a link, out of an answer with which a service does not let us in. Where to look in it is in
//! the description of the service.
//!
//! Invariant: a piece of the answer gets out only through [`plain`] and [`Refused::link`], which take nothing on trust.
use super::keys::NoKey;
use crate::fetch::Refusal;
use crate::json::{Path, text_at, whole};
use reshell_service::{Means, Read, Service, plain};

/// `secret`: what must not be shown, should the service repeat it.
pub fn understood(s: &Service, read: &Read, r: Refusal, secret: &[&str]) -> NoKey {
    let status = r.trouble.status;
    if !matches!(status, Some(401 | 403 | 429)) {
        return r.trouble.into();
    }
    let answer = whole(&r.said).ok();
    let texts = |paths: &[Path]| -> Vec<String> {
        answer.iter().flat_map(|a| paths.iter().filter_map(|p| text_at(a, p))).collect()
    };
    // This number means only one thing, whatever else is in the answer.
    let often = (status == Some(429)).then_some(Means::Often);
    let known = s.refused.known(&texts(&s.refused.reason));
    let known = known.filter(|k| often.is_none_or(|o| k.means == o));
    let means = often.or(known.map(|k| k.means));
    let mut out = NoKey::from(r.trouble);
    // One that comes again by itself has nothing to put right.
    if means != Some(Means::Often) {
        out.link = s.refused.link(&texts(&s.refused.link)).map(Box::new);
        out.sign_again = means != Some(Means::Off);
    }
    let said = || texts(&s.refused.says).iter().find_map(|t| plain(t, secret));
    match known {
        Some(k) => out.trouble.why = k.why.clone(),
        None if means.is_some() => {}
        None => {
            if let Some(more) = said().map(|t| format!("It says: {t}")).or(read.hint.clone()) {
                out.trouble.why = format!("{}. {more}", out.trouble.why);
            }
        }
    }
    out.means = means;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::Trouble;
    use reshell_service::OURS;

    /// In the forms in which Google says no, with made-up numbers.
    #[test]
    fn each_no_of_google_reads_differently() {
        let s = Service::parse("google", OURS[0].1).unwrap();
        let says = |status: u32, said: &str| {
            let trouble = Trouble { why: "It says no".into(), wait: None, status: Some(status) };
            understood(&s, &s.reads[0], Refusal { trouble, said: said.into() }, &[])
        };
        let page = "https://console.developers.google.com/apis/api/tasks.googleapis.com/overview?project=1";
        let info = r#"{"@type":"type.googleapis.com/google.rpc.ErrorInfo","reason":"SERVICE_DISABLED"}"#;
        let help =
            format!(r#"{{"@type":"type.googleapis.com/google.rpc.Help","links":[{{"url":"{page}"}}]}}"#);
        let old =
            r#"{"reason":"accessNotConfigured","extendedHelp":"https://console.developers.google.com"}"#;
        // Google does not promise an order.
        for details in [format!("{help},{info}"), format!("{info},{{}},{help}")] {
            let body = format!(
                r#"{{"error":{{"code":403,"message":"Not used","errors":[{old}],"details":[{details}]}}}}"#
            );
            let n = says(403, &body);
            assert!(n.trouble.why.contains("switched off") && !n.sign_again, "{}", n.trouble.why);
            assert_eq!((n.means, n.link.unwrap().whole()), (Some(Means::Off), page.into()));
        }
        let n = says(403, &format!(r#"{{"error":{{"errors":[{old}]}}}}"#));
        assert_eq!(n.link.unwrap().whole(), "https://console.developers.google.com/");

        let n = says(403, r#"{"error":{"errors":[{"reason":"insufficientPermissions"}],"message":"No"}}"#);
        assert!(n.trouble.why.contains("not allowed this") && n.sign_again && n.link.is_none());
        for status in [403, 429] {
            let n = says(status, r#"{"error":{"errors":[{"reason":"rateLimitExceeded"}],"message":"No"}}"#);
            assert!(n.trouble.why.contains("asked too often") && !n.sign_again);
            assert_eq!(n.means, Some(Means::Often));
        }
        // 429 is that also with another reason.
        assert_eq!(says(429, &format!(r#"{{"error":{{"errors":[{old}]}}}}"#)).means, Some(Means::Often));
        let n = says(403, r#"{"error":{"errors":[{"reason":"forbidden"}],"message":"Forbidden"}}"#);
        assert_eq!((&n.trouble.why[..], n.sign_again), ("It says no. It says: Forbidden", true));
        // What is not about being let in is left as it is.
        assert_eq!(says(404, r#"{"error":{"message":"Not Found"}}"#).trouble.why, "It says no");
    }
}
