//! One line out of a program and its arguments, because Windows hands over a line and no list. The program takes it apart
//! again by the rules of `CommandLineToArgvW` and of the C library, which are the ones that are followed here.
use std::path::Path;

/// What Windows takes, with the zero at the end.
const LONGEST: usize = 32_767;

/// Ends with a zero.
pub fn line(program: &Path, args: &[String]) -> Result<Vec<u16>, String> {
    let program = program.to_str().filter(|p| !p.contains(['"', '\0'])).ok_or("its path has odd letters")?;
    // The first one has a rule of its own: nothing in it is ever escaped.
    let mut out = format!("\"{program}\"");
    for a in args {
        if a.contains('\0') {
            return Err("an argument cannot have a zero in it".into());
        }
        out.push(' ');
        add(&mut out, a);
    }
    let out: Vec<u16> = out.encode_utf16().chain([0]).collect();
    if out.len() > LONGEST { Err("its arguments are too long for Windows".into()) } else { Ok(out) }
}

fn add(out: &mut String, a: &str) {
    if !a.is_empty() && !a.contains([' ', '\t', '\n', '\u{b}', '"']) {
        return out.push_str(a);
    }
    out.push('"');
    let mut slashes = 0;
    for c in a.chars() {
        match c {
            '\\' => slashes += 1,
            // Before a quote each \ counts for half, and one more makes the quote a letter.
            '"' => {
                out.extend(std::iter::repeat_n('\\', slashes + 1));
                slashes = 0;
            }
            _ => slashes = 0,
        }
        out.push(c);
    }
    out.extend(std::iter::repeat_n('\\', slashes));
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::UI::Shell::CommandLineToArgvW;
    use windows::core::PCWSTR;

    fn apart(line: &[u16]) -> Vec<String> {
        let mut many = 0;
        unsafe {
            let all = CommandLineToArgvW(PCWSTR(line.as_ptr()), &mut many);
            let out = (0..many as usize).map(|i| (*all.add(i)).to_string().unwrap()).collect();
            LocalFree(Some(HLOCAL(all as _)));
            out
        }
    }

    #[test]
    fn what_goes_in_comes_out() {
        let args: Vec<String> = [
            "",
            "a",
            "a b",
            "\"",
            "\\",
            "\\\\",
            "\\\"",
            "a\\",
            "a b\\",
            "a b\\\\",
            "say \"hi\"",
            "a\\\\\"b c",
            "& del *",
            "%PATH%",
            "^|>",
            "\t",
            "line\nline",
            "ü €",
            "--x=\"y z\"",
            r"C:\Program Files\x\",
        ]
        .map(String::from)
        .to_vec();
        let program = Path::new(r"C:\Program Files\a b.exe");
        let back = apart(&line(program, &args).unwrap());
        assert_eq!(back[0], program.to_str().unwrap());
        assert_eq!(back[1..], args);
        // Every mix of the letters that matter.
        let mix = ['\\', '"', ' ', 'x'];
        for n in 0..4usize.pow(6) {
            let a: String = (0..6).map(|i| mix[n / 4usize.pow(i) % 4]).collect();
            let args = vec![a, "end".into()];
            assert_eq!(apart(&line(program, &args).unwrap())[1..], args);
        }
    }

    #[test]
    fn what_windows_cannot_take_is_refused() {
        let p = Path::new(r"C:\a.exe");
        assert!(line(p, &["a\0b".into()]).is_err());
        assert!(line(p, &["x".repeat(LONGEST)]).is_err_and(|e| e.contains("too long")));
        assert!(line(Path::new("C:\\a\".exe"), &[]).is_err());
    }
}
