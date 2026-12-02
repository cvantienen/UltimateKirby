use std::{collections::VecDeque, ffi::CString, sync::Mutex};

const CAPACITY: usize = 128;
const LINE_BYTES: usize = 240;
#[derive(Default)]
struct RuntimeLogs {
    session: usize,
    events: VecDeque<CString>,
    next: u64,
    anchor: Option<u64>,
    offset: usize,
}
static LOGS: Mutex<RuntimeLogs> = Mutex::new(RuntimeLogs {
    session: 0,
    events: VecDeque::new(),
    next: 0,
    anchor: None,
    offset: 0,
});

pub struct Page {
    pub events: Vec<CString>,
    pub first: usize,
    pub last: usize,
    pub total: usize,
    pub newer: u64,
    pub history: bool,
}

pub(super) fn recording_session(generation: usize) -> usize {
    if generation & 1 != 0 {
        generation
    } else {
        generation.wrapping_sub(1)
    }
}

pub(super) fn record(session: usize, message: &str) {
    let Ok(mut logs) = LOGS.try_lock() else {
        return;
    };
    if logs.session != session {
        *logs = RuntimeLogs {
            session,
            ..RuntimeLogs::default()
        };
    }
    logs.record(message);
}

impl RuntimeLogs {
    fn record(&mut self, message: &str) {
        let mut text = String::new();
        let mut truncated = false;
        for word in message.split_whitespace() {
            for ch in word.chars().chain(std::iter::once(' ')) {
                let ch = if ch == '\0' { ' ' } else { ch };
                if text.len() + ch.len_utf8() > LINE_BYTES - 3 {
                    truncated = true;
                    break;
                }
                text.push(ch);
            }
            if truncated {
                break;
            }
        }
        if text.is_empty() {
            return;
        }
        text.truncate(text.trim_end().len());
        if truncated {
            text.push_str("…");
        }
        if self.events.len() == CAPACITY {
            self.events.pop_front();
        }
        self.events.push_back(CString::new(text).unwrap());
        self.next = self.next.saturating_add(1);
    }

    fn page(&mut self, offset: usize, rows: usize) -> Page {
        let oldest = self.next.saturating_sub(self.events.len() as u64);
        let newest = self.next.saturating_sub(1);
        if offset == 0 {
            self.anchor = None;
        } else if let Some(anchor) = self.anchor {
            self.anchor = Some(
                if offset >= self.offset {
                    anchor.saturating_sub((offset - self.offset) as u64)
                } else {
                    anchor.saturating_add((self.offset - offset) as u64)
                }
                .clamp(oldest, newest.max(oldest)),
            );
        } else {
            self.anchor = Some(newest.saturating_sub(offset as u64).max(oldest));
        }
        self.offset = offset;
        let end = self
            .anchor
            .map_or(self.events.len(), |anchor| {
                let anchor = anchor.clamp(oldest, newest.max(oldest));
                self.anchor = Some(anchor);
                (anchor - oldest + 1) as usize
            })
            .min(self.events.len());
        let start = end.saturating_sub(rows.max(1));
        Page {
            events: self.events.range(start..end).cloned().collect(),
            first: if end == 0 { 0 } else { start + 1 },
            last: end,
            total: self.events.len(),
            newer: self
                .anchor
                .map_or(0, |anchor| newest.saturating_sub(anchor)),
            history: offset != 0,
        }
    }
}

pub(super) fn page(generation: usize, offset: usize, rows: usize) -> Option<Page> {
    let mut logs = LOGS.try_lock().ok()?;
    if logs.session != recording_session(generation) {
        return None;
    }
    Some(logs.page(offset, rows.min(CAPACITY)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_compact_bounded_and_utf8_safe() {
        let mut logs = RuntimeLogs::default();
        logs.record("Event started\n  Result: confirmed\n");
        assert_eq!(
            logs.events[0].to_str().unwrap(),
            "Event started Result: confirmed"
        );
        logs.record(&format!("nul\0{}", "🦀".repeat(100)));
        let text = logs.events.back().unwrap().to_str().unwrap();
        assert!(text.len() <= LINE_BYTES && text.ends_with('…'));
        for i in 0..140 {
            logs.record(&format!("event {i}"));
        }
        assert_eq!(logs.events.len(), CAPACITY);
        let page = logs.page(0, 4);
        assert_eq!(page.events.len(), 4);
        assert_eq!(page.events.last().unwrap().to_str().unwrap(), "event 139");
    }

    #[test]
    fn history_stays_anchored_until_navigation_or_return_to_live() {
        let mut logs = RuntimeLogs::default();
        for i in 0..20 {
            logs.record(&format!("event {i}"));
        }
        let before = logs.page(5, 3);
        logs.record("event 20");
        let after = logs.page(5, 3);
        assert_eq!(before.events, after.events);
        assert_eq!(after.newer, 6);
        assert_eq!(
            logs.page(4, 3).events.last().unwrap().to_str().unwrap(),
            "event 15"
        );
        let live = logs.page(0, 3);
        assert!(!live.history);
        assert_eq!(live.events.last().unwrap().to_str().unwrap(), "event 20");
    }

    #[test]
    fn recording_pause_retains_events_and_new_session_resets_history() {
        let _serial = super::super::TEST_LOCK.lock().unwrap();
        record(3, "first session");
        assert_eq!(
            page(4, 0, 3).unwrap().events[0].to_str().unwrap(),
            "first session"
        );
        assert!(page(5, 0, 3).is_none());
        record(5, "new session");
        let page = page(5, 0, 3).unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.events[0].to_str().unwrap(), "new session");
        assert!(!page.history);
    }

    #[test]
    fn evicted_history_clamps_and_empty_pages_are_safe() {
        let mut logs = RuntimeLogs::default();
        assert!(logs.page(127, 0).events.is_empty());
        for i in 0..140 {
            logs.record(&format!("event {i}"));
        }
        logs.page(0, 3);
        logs.page(127, 3);
        logs.record("event 140");
        let page = logs.page(127, 3);
        assert_eq!(page.events[0].to_str().unwrap(), "event 13");
        assert_eq!((page.first, page.last, page.total), (1, 1, 128));
        assert_eq!(recording_session(4), 3);
    }
}
