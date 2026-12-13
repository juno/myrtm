//! Pure parsing of the input box's text for the edit keys (`d`, `s`, `f`).

use chrono::{Days, NaiveDate};
use myrtm_core::recurrence::Recurrence;
use myrtm_core::task::{Priority, Task, parse_line};

/// `YYYY-MM-DD` / `today` / `tomorrow`; empty means "no due date".
pub fn parse_due_input(s: &str, today: NaiveDate) -> Result<Option<NaiveDate>, String> {
    match s.trim() {
        "" => Ok(None),
        "today" => Ok(Some(today)),
        "tomorrow" => Ok(Some(today + Days::new(1))),
        s => s
            .parse()
            .map(Some)
            .map_err(|_| format!("日付が読めません: {s}（YYYY-MM-DD / today / tomorrow）")),
    }
}

/// Space-separated tags, each with or without a leading `#`.
/// All-digit tags are dropped: `#12` would read back as title text.
pub fn parse_tags_input(s: &str) -> Vec<String> {
    s.split_whitespace()
        .map(|t| t.strip_prefix('#').unwrap_or(t))
        .filter(|t| t.chars().any(|c| !c.is_ascii_digit()))
        .map(String::from)
        .collect()
}

/// Empty clears the recurrence; otherwise it must parse and the task needs a due date.
/// Returns the normalized rule.
pub fn parse_recurrence_input(s: &str, has_due: bool) -> Result<Option<String>, String> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    let r = Recurrence::parse(s).ok_or(format!("繰り返しが読めません: {s}"))?;
    if !has_due {
        return Err("繰り返しには期限が必要です".into());
    }
    Ok(Some(r.to_string()))
}

/// Err if writing `task` as a line would read back as a different task.
pub fn check_round_trip(task: &Task) -> Result<(), String> {
    if parse_line(&task.to_line()).as_ref() != Some(task) {
        return Err("タイトルに #タグ や 📅 などの記号は入れられません（s や d で変更してね）".into());
    }
    Ok(())
}

/// Index of the list `delta` steps from `current` (wrapping); with no current list
/// (Today / Postponed) forward goes to the first and backward to the last.
pub fn cycle_index(current: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match current {
        Some(c) => (c as isize + delta).rem_euclid(len as isize) as usize,
        None if delta >= 0 => 0,
        None => len - 1,
    })
}

/// A new title. Rejects text that would read back as metadata (`#tag`, `📅 …`, `postponed:` …).
pub fn parse_title_input(s: &str) -> Result<String, String> {
    let title = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return Err("タイトルが空です".into());
    }
    let task = Task {
        done: false,
        title: title.clone(),
        priority: Priority::None,
        due: None,
        recurrence: None,
        tags: vec![],
        postponed: 0,
        completed: None,
        list: None,
    };
    check_round_trip(&task)?;
    Ok(title)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn due_input() {
        let today = d(2026, 12, 13);
        assert_eq!(parse_due_input("2026-12-31", today), Ok(Some(d(2026, 12, 31))));
        assert_eq!(parse_due_input(" today ", today), Ok(Some(today)));
        assert_eq!(parse_due_input("tomorrow", today), Ok(Some(d(2026, 12, 14))));
        assert_eq!(parse_due_input("  ", today), Ok(None));
        assert!(parse_due_input("2026-13-01", today).is_err());
        assert!(parse_due_input("next week", today).is_err());
    }

    #[test]
    fn tags_input() {
        assert_eq!(parse_tags_input(" #経理  dev # "), vec!["経理", "dev"]);
        assert_eq!(parse_tags_input(""), Vec::<String>::new());
        // `#12` would read back as title text, so all-digit tags are dropped.
        assert_eq!(parse_tags_input("12 #34 v2"), vec!["v2"]);
    }

    #[test]
    fn title_input() {
        assert!(parse_title_input("fix #bug").is_err());
        assert_eq!(parse_title_input("Issue #12 を直す"), Ok("Issue #12 を直す".into()));
        assert!(parse_title_input("buy 📅 2026-01-01").is_err());
        assert!(parse_title_input("a postponed:3").is_err());
        assert_eq!(parse_title_input("  a  b "), Ok("a b".into()));
        assert!(parse_title_input("").is_err());
    }

    #[test]
    fn smart_add_titles_that_read_back_as_metadata_are_rejected() {
        let today = d(2026, 12, 13);
        for bad in ["buy 📅 2026-01-01", "x postponed:3", "y list:Work"] {
            let task = myrtm_core::smart_add::parse_smart_add(bad, today).unwrap();
            assert!(check_round_trip(&task).is_err(), "{bad}");
        }
        let ok = myrtm_core::smart_add::parse_smart_add("buy milk ^tomorrow #home !1", today).unwrap();
        assert_eq!(check_round_trip(&ok), Ok(()));
    }

    #[test]
    fn cycle_index_wraps() {
        assert_eq!(cycle_index(Some(0), 3, 1), Some(1));
        assert_eq!(cycle_index(Some(2), 3, 1), Some(0));
        assert_eq!(cycle_index(Some(0), 3, -1), Some(2));
        assert_eq!(cycle_index(None, 3, 1), Some(0));
        assert_eq!(cycle_index(None, 3, -1), Some(2));
        assert_eq!(cycle_index(Some(0), 0, 1), None);
    }

    #[test]
    fn recurrence_input() {
        assert_eq!(parse_recurrence_input("every week on monday", true), Ok(Some("every week on Monday".into())));
        assert_eq!(parse_recurrence_input(" ", false), Ok(None));
        assert!(parse_recurrence_input("every 2 months", true).is_err());
        assert!(parse_recurrence_input("every day", false).is_err());
    }
}
