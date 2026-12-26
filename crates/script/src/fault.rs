//! From an error of Luau to a problem with file and line, as for a mistake in the skin file.
use crate::{MOST_MEMORY, MOST_TIME};
use mlua::{Error, Lua};
use reshell_skin::Problem;

/// Longer messages can only come from a script that makes them so.
const MOST: usize = 300;

pub fn problem(file: &str, e: &Error) -> Problem {
    let (line, message) = told(file, e);
    let mut message: String = message.trim().chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if let Some((at, _)) = message.char_indices().nth(MOST) {
        message.truncate(at);
        message.push('…');
    }
    Problem { file: file.into(), line, column: 0, message }
}

fn told(file: &str, e: &Error) -> (usize, String) {
    match e {
        Error::SyntaxError { message, .. } | Error::RuntimeError(message) => place(file, message),
        Error::MemoryError(_) => {
            (0, format!("The script used more than {} MB of memory", MOST_MEMORY / 1024 / 1024))
        }
        // One of our own functions refused. Where it was called from is only in the list of calls.
        Error::CallbackError { traceback, cause } => match told(file, cause) {
            (0, m) => (traceback.lines().find_map(|l| line(file, l.trim())).map_or(0, |l| l.0), m),
            found => found,
        },
        Error::BadArgument { cause, .. } | Error::WithContext { cause, .. } => told(file, cause),
        Error::FromLuaConversionError { from, to, .. } => (0, format!("This needs a {to}, not {from}")),
        e => (0, e.to_string()),
    }
}

/// `toss.luau:12: message` as line and message, without the list of calls that may follow.
fn place(file: &str, text: &str) -> (usize, String) {
    let text = text.split("\nstack traceback").next().unwrap_or(text);
    let (n, rest) = line(file, text).unwrap_or((0, text));
    (n, rest.trim_start_matches(':').trim().into())
}

fn line<'t>(file: &str, text: &'t str) -> Option<(usize, &'t str)> {
    let rest = text.strip_prefix(file)?.strip_prefix(':')?;
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    Some((rest[..digits].parse().ok()?, &rest[digits..]))
}

/// The message for a script that takes too long, with the line it is at.
pub fn too_long(lua: &Lua, file: &str) -> String {
    // The innermost one may be a function of Luau itself, which has no lines.
    let at = (0..8).find_map(|level| lua.inspect_stack(level, |d| d.current_line()).flatten());
    let ms = MOST_TIME.as_millis();
    let what = format!("The script ran longer than {ms} ms. Does a loop here never end?");
    at.map_or(what.clone(), |l| format!("{file}:{l}: {what}"))
}

pub fn missing(file: &str, function: &str) -> Problem {
    let message = format!("There is no function \"{function}\", but \"run {function}\" asks for it");
    Problem { file: file.into(), line: 0, column: 0, message }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_is_found() {
        let p = |e| problem("a.luau", &e);
        let e = p(Error::RuntimeError("a.luau:12: no\nstack traceback:\na.luau:3".into()));
        assert_eq!((e.line, e.message.as_str()), (12, "no"));
        assert_eq!(p(Error::RuntimeError("b.luau:12: no".into())).line, 0);
        let long = p(Error::RuntimeError("é\n".repeat(900)));
        assert!(long.message.chars().count() <= MOST + 1 && !long.message.contains('\n'));
    }
}
