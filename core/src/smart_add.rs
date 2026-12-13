use crate::recurrence::Recurrence;
use crate::task::{tag_of, Priority, Task};
use chrono::{Days, NaiveDate};

#[derive(Debug, PartialEq, Eq)]
pub enum SmartAddError {
    EmptyTitle,
    BadDate(String),
    UnknownRecurrence(String),
    RecurrenceWithoutDue,
}

pub fn parse_smart_add(input: &str, today: NaiveDate) -> Result<Task, SmartAddError> {
    let is_marker = |t: &str| t.starts_with(['!', '^']) || tag_of(t).is_some();
    let toks: Vec<&str> = input.split_whitespace().collect();
    let mut task = Task {
        done: false,
        title: String::new(),
        priority: Priority::None,
        due: None,
        recurrence: None,
        tags: vec![],
        postponed: 0,
        completed: None,
        list: None,
    };
    let mut title: Vec<&str> = vec![];
    let mut i = 0;
    while i < toks.len() {
        let tok = toks[i];
        i += 1;
        if let Some(rule) = tok.strip_prefix('*') {
            // The rule runs up to the next `!` `^` `#` token.
            let mut words: Vec<&str> = Some(rule).filter(|r| !r.is_empty()).into_iter().collect();
            while i < toks.len() && !is_marker(toks[i]) {
                words.push(toks[i]);
                i += 1;
            }
            let rule = words.join(" ");
            let r = Recurrence::parse(&rule).ok_or(SmartAddError::UnknownRecurrence(rule))?;
            task.recurrence = Some(r.to_string());
        } else if let Some(date) = tok.strip_prefix('^') {
            task.due = Some(match date {
                "today" => today,
                "tomorrow" => today + Days::new(1),
                _ => date.parse().map_err(|_| SmartAddError::BadDate(date.into()))?,
            });
        } else if let Some(p) = match tok {
            "!1" => Some(Priority::P1),
            "!2" => Some(Priority::P2),
            "!3" => Some(Priority::P3),
            _ => None,
        } {
            task.priority = p;
        } else if let Some(tag) = tag_of(tok) {
            task.tags.push(tag.into());
        } else {
            title.push(tok);
        }
    }
    if title.is_empty() {
        return Err(SmartAddError::EmptyTitle);
    }
    if task.recurrence.is_some() && task.due.is_none() {
        return Err(SmartAddError::RecurrenceWithoutDue);
    }
    task.title = title.join(" ");
    Ok(task)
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
    fn numeric_hash_stays_in_title() {
        let t = parse_smart_add("Issue #12 を直す #dev", today()).unwrap();
        assert_eq!(t.title, "Issue #12 を直す");
        assert_eq!(t.tags, vec!["dev"]);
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
