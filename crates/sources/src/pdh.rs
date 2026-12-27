//! One performance counter of Windows, by its English name.
use windows::Win32::System::Performance::*;
use windows::core::HSTRING;

/// Do not cut a load at 100. Not in the crate `windows`.
const NO_CAP: u32 = 0x8000;
const NOTHING_LIKE_IT: [u32; 2] = [PDH_CSTATUS_NO_OBJECT, PDH_CSTATUS_NO_COUNTER];

/// The names and values that a counter has now.
pub type Values = Vec<(String, f64)>;

/// Asks for one counter. Most say something only from the second look on, because they count what happened in between.
pub struct Query {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    /// Kept, because hundreds of entries come each time. Of numbers with 8 bytes, so that it begins where Windows wants.
    room: Vec<u64>,
}

impl Drop for Query {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

fn failed(path: &str, code: u32) -> String {
    if NOTHING_LIKE_IT.contains(&code) {
        return format!("Windows has no counter called \"{path}\" on this computer");
    }
    format!("Windows cannot read the counter \"{path}\" (error {code:#x})")
}

impl Query {
    /// The first one in a program takes Windows about a second, because it reads the names of all counters.
    pub fn new(path: &str) -> Result<Query, String> {
        let mut q = PDH_HQUERY::default();
        let code = unsafe { PdhOpenQueryW(None, 0, &mut q) };
        if code != 0 {
            return Err(failed(path, code));
        }
        let mut made = Query { query: q, counter: PDH_HCOUNTER::default(), room: vec![] };
        let code = unsafe { PdhAddEnglishCounterW(q, &HSTRING::from(path), 0, &mut made.counter) };
        if code == 0 { Ok(made) } else { Err(failed(path, code)) }
    }

    /// Look now. `None`: one more look is needed.
    pub fn read(&mut self, path: &str) -> Result<Option<Values>, String> {
        match unsafe { PdhCollectQueryData(self.query) } {
            0 => {}
            // Nothing fits the name at the moment, such as a program that does not run.
            PDH_NO_DATA | PDH_CSTATUS_NO_INSTANCE => return Ok(Some(vec![])),
            code => return Err(failed(path, code)),
        }
        let how = PDH_FMT(PDH_FMT_DOUBLE.0 | NO_CAP);
        // More can come up between two questions.
        for _ in 0..3 {
            let (mut bytes, mut count) = ((self.room.len() * 8) as u32, 0);
            let room = (bytes > 0).then_some(self.room.as_mut_ptr().cast());
            match unsafe { PdhGetFormattedCounterArrayW(self.counter, how, &mut bytes, &mut count, room) } {
                0 => return Ok(self.values(count)),
                PDH_MORE_DATA => self.room.resize(bytes as usize / 8 + 128, 0),
                PDH_INVALID_DATA | PDH_CSTATUS_INVALID_DATA | PDH_CALC_NEGATIVE_DENOMINATOR => {
                    return Ok(None);
                }
                PDH_CSTATUS_NO_INSTANCE => return Ok(Some(vec![])),
                code => return Err(failed(path, code)),
            }
        }
        Err(failed(path, PDH_MORE_DATA))
    }

    fn values(&self, count: u32) -> Option<Values> {
        if count == 0 || self.room.is_empty() {
            return Some(vec![]);
        }
        // Windows has just put so many of them there, with their names behind them in the same room.
        let all = unsafe {
            std::slice::from_raw_parts(
                self.room.as_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(),
                count as usize,
            )
        };
        let good = |s: u32| s == PDH_CSTATUS_VALID_DATA || s == PDH_CSTATUS_NEW_DATA;
        let out: Values = (all.iter().filter(|i| good(i.FmtValue.CStatus)))
            .map(|i| unsafe {
                let name =
                    if i.szName.is_null() { String::new() } else { i.szName.to_string().unwrap_or_default() };
                (name, i.FmtValue.Anonymous.doubleValue)
            })
            .filter(|v| v.1.is_finite())
            .collect();
        // Those that came up just now have only been looked at once.
        (!out.is_empty()).then_some(out)
    }
}
