//! Pure parsing of the input box's text for the edit keys (`d`, `s`, `f`).

use chrono::NaiveDate;

/// `YYYY-MM-DD` / `today` / `tomorrow`; empty means "no due date".
pub fn parse_due_input(s: &str, today: NaiveDate) -> Result<Option<NaiveDate>, String> {
    let _ = (s, today);
    Ok(None)
}

/// Space-separated tags, each with or without a leading `#`.
pub fn parse_tags_input(s: &str) -> Vec<String> {
    let _ = s;
    vec![]
}

/// Empty clears the recurrence; otherwise it must parse and the task needs a due date.
/// Returns the normalized rule.
pub fn parse_recurrence_input(s: &str, has_due: bool) -> Result<Option<String>, String> {
    let _ = (s, has_due);
    Ok(None)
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
    fn recurrence_input() {
        assert_eq!(parse_recurrence_input("every week on monday", true), Ok(Some("every week on Monday".into())));
        assert_eq!(parse_recurrence_input(" ", false), Ok(None));
        assert!(parse_recurrence_input("every 2 months", true).is_err());
        assert!(parse_recurrence_input("every day", false).is_err());
    }
}
