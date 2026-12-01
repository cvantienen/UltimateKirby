use std::{collections::VecDeque, ffi::{CStr, CString}, sync::Mutex};

const CAPACITY: usize = 128;
const LINE_BYTES: usize = 240;
static LOGS: Mutex<VecDeque<CString>> = Mutex::new(VecDeque::new());

pub(super) fn record(message: &str) {
    let Ok(mut logs) = LOGS.try_lock() else { return; };
    record_into(&mut logs, message);
}

fn record_into(logs: &mut VecDeque<CString>, message: &str) {
    for line in message.lines().take(8) {
        let mut end = line.len().min(LINE_BYTES);
        while !line.is_char_boundary(end) { end -= 1; }
        let text = line[..end].replace('\0', " ");
        if logs.len() == CAPACITY { logs.pop_front(); }
        logs.push_back(CString::new(text).unwrap());
    }
}

pub(super) fn with_lines(offset: usize, draw: impl FnMut(&CStr)) -> bool {
    let Ok(logs) = LOGS.try_lock() else { return false; };
    draw_lines(&logs, offset, draw)
}

fn draw_lines(logs: &VecDeque<CString>, offset: usize, mut draw: impl FnMut(&CStr)) -> bool {
    let end = logs.len().saturating_sub(offset.min(logs.len().saturating_sub(1)));
    for line in logs.range(end.saturating_sub(10)..end) { draw(line); }
    !logs.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runtime_logs_are_bounded_utf8_safe_and_scrollable_without_training() {
        // Exercise storage independently of the persistent background writer.
        let mut logs = VecDeque::new();
        for i in 0..140 { record_into(&mut logs, &format!("event {i}")); }
        assert_eq!(logs.len(), CAPACITY);
        let mut newest = Vec::new();
        assert!(draw_lines(&logs, 0, |s| newest.push(s.to_str().unwrap().to_owned())));
        assert_eq!(newest.last().unwrap(), "event 139");
        let mut older = Vec::new();
        draw_lines(&logs, 10, |s| older.push(s.to_str().unwrap().to_owned()));
        assert_eq!(older.last().unwrap(), "event 129");
        record_into(&mut logs, &format!("nul\0{}", "🦀".repeat(100)));
        let mut oldest = Vec::new();
        draw_lines(&logs, usize::MAX, |s| oldest.push(s.to_str().unwrap().to_owned()));
        assert_eq!(oldest, ["event 13"]);
        let last = logs.back().unwrap();
        assert!(last.to_bytes().len() <= LINE_BYTES);
        assert!(last.to_str().is_ok());
    }
}
