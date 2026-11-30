use std::{collections::VecDeque, ffi::{CStr, CString}, sync::Mutex};

const CAPACITY: usize = 128;
const LINE_BYTES: usize = 240;
static LOGS: Mutex<VecDeque<CString>> = Mutex::new(VecDeque::new());

pub(super) fn record(message: &str) {
    let Ok(mut logs) = LOGS.try_lock() else { return; };
    for line in message.lines().take(8) {
        let mut end = line.len().min(LINE_BYTES);
        while !line.is_char_boundary(end) { end -= 1; }
        let text = line[..end].replace('\0', " ");
        if logs.len() == CAPACITY { logs.pop_front(); }
        logs.push_back(CString::new(text).unwrap());
    }
}

pub(super) fn with_lines(offset: usize, mut draw: impl FnMut(&CStr)) -> bool {
    let Ok(logs) = LOGS.try_lock() else { return false; };
    let end = logs.len().saturating_sub(offset.min(logs.len().saturating_sub(1)));
    for line in logs.range(end.saturating_sub(10)..end) { draw(line); }
    !logs.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runtime_logs_are_bounded_utf8_safe_and_scrollable_without_training() {
        let _guard = super::super::TEST_LOCK.lock().unwrap();
        LOGS.lock().unwrap().clear();
        for i in 0..140 { record(&format!("event {i}")); }
        assert_eq!(LOGS.lock().unwrap().len(), CAPACITY);
        let mut newest = Vec::new();
        assert!(with_lines(0, |s| newest.push(s.to_str().unwrap().to_owned())));
        assert_eq!(newest.last().unwrap(), "event 139");
        let mut older = Vec::new();
        with_lines(10, |s| older.push(s.to_str().unwrap().to_owned()));
        assert_eq!(older.last().unwrap(), "event 129");
        record(&format!("nul\0{}", "🦀".repeat(100)));
        let mut oldest = Vec::new();
        with_lines(usize::MAX, |s| oldest.push(s.to_str().unwrap().to_owned()));
        assert_eq!(oldest, ["event 13"]);
        let logs = LOGS.lock().unwrap();
        let last = logs.back().unwrap();
        assert!(last.to_bytes().len() <= LINE_BYTES);
        assert!(last.to_str().is_ok());
    }
}
