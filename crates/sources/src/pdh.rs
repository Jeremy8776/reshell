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
    /// It counts the time that something did nothing, and Windows turns that around, such as the load of a processor.
    counts_rest: bool,
    /// It has been looked at before, so there is something to compare with.
    looked: bool,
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

/// What an entry says, when that is of use.
///
/// Windows counts rest in steps of 15.6 ms, so within a short time there can be more rest than time. Up to about a tenth
/// too much it says 0 itself, and beyond that it calls the value invalid. Something that only rested has a load of 0.
fn value(status: u32, value: f64, only_rested: bool) -> Option<f64> {
    match status {
        PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA => Some(value).filter(|v| v.is_finite()),
        PDH_CSTATUS_INVALID_DATA if only_rested => Some(0.0),
        _ => None,
    }
}

impl Query {
    /// The first one in a program takes Windows about a second, because it reads the names of all counters.
    pub fn new(path: &str) -> Result<Query, String> {
        let mut q = PDH_HQUERY::default();
        let code = unsafe { PdhOpenQueryW(None, 0, &mut q) };
        if code != 0 {
            return Err(failed(path, code));
        }
        let counter = PDH_HCOUNTER::default();
        let mut made = Query { query: q, counter, counts_rest: false, looked: false, room: vec![] };
        let code = unsafe { PdhAddEnglishCounterW(q, &HSTRING::from(path), 0, &mut made.counter) };
        if code != 0 {
            return Err(failed(path, code));
        }
        made.counts_rest = made.kind() & PERF_INVERSE_COUNTER != 0;
        Ok(made)
    }

    /// The type of the counter, as Windows has it. 0 when it does not say.
    fn kind(&self) -> u32 {
        let mut bytes = 0;
        unsafe { PdhGetCounterInfoW(self.counter, false, &mut bytes, None) };
        // Its names come behind it in the same room.
        let mut room = vec![0u64; (bytes as usize).max(size_of::<PDH_COUNTER_INFO_W>()).div_ceil(8)];
        let mut bytes = (room.len() * 8) as u32;
        let info = room.as_mut_ptr().cast::<PDH_COUNTER_INFO_W>();
        let code = unsafe { PdhGetCounterInfoW(self.counter, false, &mut bytes, Some(info)) };
        if code == 0 { unsafe { (*info).dwType } } else { 0 }
    }

    /// Look now. `None`: one more look is needed.
    pub fn read(&mut self, path: &str) -> Result<Option<Values>, String> {
        match unsafe { PdhCollectQueryData(self.query) } {
            0 => {}
            // Nothing fits the name at the moment, such as a program that does not run.
            PDH_NO_DATA | PDH_CSTATUS_NO_INSTANCE => return Ok(Some(vec![])),
            code => return Err(failed(path, code)),
        }
        let again = std::mem::replace(&mut self.looked, true);
        let how = PDH_FMT(PDH_FMT_DOUBLE.0 | NO_CAP);
        // More can come up between two questions.
        for _ in 0..3 {
            let (mut bytes, mut count) = ((self.room.len() * 8) as u32, 0);
            let room = (bytes > 0).then_some(self.room.as_mut_ptr().cast());
            match unsafe { PdhGetFormattedCounterArrayW(self.counter, how, &mut bytes, &mut count, room) } {
                0 => return Ok(self.values(count, again && self.counts_rest)),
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

    fn values(&self, count: u32, only_rested: bool) -> Option<Values> {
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
        let one = |i: &PDH_FMT_COUNTERVALUE_ITEM_W| {
            let v = value(i.FmtValue.CStatus, unsafe { i.FmtValue.Anonymous.doubleValue }, only_rested)?;
            let name = if i.szName.is_null() {
                String::new()
            } else {
                unsafe { i.szName.to_string() }.unwrap_or_default()
            };
            Some((name, v))
        };
        let out: Values = all.iter().filter_map(one).collect();
        // Those that came up just now have only been looked at once.
        (!out.is_empty()).then_some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_rest_than_time_is_no_load() {
        assert_eq!(value(PDH_CSTATUS_VALID_DATA, 12.5, true), Some(12.5));
        assert_eq!(value(PDH_CSTATUS_NEW_DATA, 12.5, false), Some(12.5));
        assert_eq!(value(PDH_CSTATUS_INVALID_DATA, 7.0, true), Some(0.0));
        // Any other counter has nothing to say then, and neither has something that is gone.
        assert_eq!(value(PDH_CSTATUS_INVALID_DATA, 7.0, false), None);
        assert_eq!(value(PDH_CSTATUS_NO_INSTANCE, 7.0, true), None);
        assert_eq!(value(PDH_CSTATUS_VALID_DATA, f64::NAN, true), None);
    }

    #[test]
    fn windows_says_which_counters_count_rest() {
        let rest = |path| Query::new(path).unwrap().counts_rest;
        assert!(rest(r"\Processor(*)\% Processor Time"));
        assert!(!rest(r"\Processor(*)\% User Time"));
        assert!(!rest(r"\Memory\Available MBytes"));
    }

    #[test]
    fn the_free_room_of_a_disk_is_known_at_the_first_look() {
        let path = r"\LogicalDisk(C:)\% Free Space";
        let all = Query::new(path).unwrap().read(path).unwrap().expect("no second look is needed");
        assert!(all.len() == 1 && (0.0..=100.0).contains(&all[0].1), "{all:?}");
    }
}
