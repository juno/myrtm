use crate::task::{Priority, Task};
use chrono::NaiveDate;

#[derive(Debug, PartialEq, Eq)]
pub enum SmartAddError {
    EmptyTitle,
    BadDate(String),
    UnknownRecurrence(String),
    RecurrenceWithoutDue,
}

pub fn parse_smart_add(input: &str, today: NaiveDate) -> Result<Task, SmartAddError> {
    let _ = (input, today);
    Err(SmartAddError::EmptyTitle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn today() -> NaiveDate {
        d(2026, 12, 13)
    }

    #[test]
    fn full_input() {
        let t = parse_smart_add("請求書を送る !1 ^2026-12-15 #経理", today()).unwrap();
        assert_eq!((t.title.as_str(), t.priority, t.due), ("請求書を送る", Priority::P1, Some(d(2026, 12, 15))));
        assert_eq!(t.tags, vec!["経理"]);
    }

    #[test]
    fn relative_dates() {
        assert_eq!(parse_smart_add("a ^today", today()).unwrap().due, Some(d(2026, 12, 13)));
        assert_eq!(parse_smart_add("a ^tomorrow", today()).unwrap().due, Some(d(2026, 12, 14)));
    }

    #[test]
    fn recurrence_is_normalized() {
        let t = parse_smart_add("ゴミ出し ^2026-12-14 *every week on monday", today()).unwrap();
        assert_eq!(t.recurrence.as_deref(), Some("every week on Monday"));
    }

    #[test]
    fn errors() {
        assert_eq!(parse_smart_add("a *every 2 months ^today", today()), Err(SmartAddError::UnknownRecurrence("every 2 months".into())));
        assert_eq!(parse_smart_add("a *every day", today()), Err(SmartAddError::RecurrenceWithoutDue));
        assert_eq!(parse_smart_add("a ^2026-13-01", today()), Err(SmartAddError::BadDate("2026-13-01".into())));
        assert_eq!(parse_smart_add("!1 #x", today()), Err(SmartAddError::EmptyTitle));
    }
}
