use chrono::NaiveDate;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    P1,
    P2,
    P3,
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub done: bool,
    pub title: String,
    pub priority: Priority,
    pub due: Option<NaiveDate>,
    pub recurrence: Option<String>,
    pub tags: Vec<String>,
    pub postponed: u32,
    pub completed: Option<NaiveDate>,
    pub list: Option<String>,
}

pub fn parse_line(_line: &str) -> Option<Task> {
    None
}

impl Task {
    pub fn to_line(&self) -> String {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn parses_full_line() {
        let t = parse_line("- [ ] 請求書を送る ⏫ 📅 2026-12-15 #経理 postponed:3").unwrap();
        assert!(!t.done);
        assert_eq!(t.title, "請求書を送る");
        assert_eq!(t.priority, Priority::P1);
        assert_eq!(t.due, Some(d(2026, 12, 15)));
        assert_eq!(t.tags, vec!["経理"]);
        assert_eq!(t.postponed, 3);
    }

    #[test]
    fn parses_recurrence_until_next_marker() {
        let t = parse_line("- [ ] ゴミ出し 🔁 every week on Monday 📅 2026-12-14").unwrap();
        assert_eq!(t.recurrence.as_deref(), Some("every week on Monday"));
        assert_eq!(t.due, Some(d(2026, 12, 14)));
    }

    #[test]
    fn parses_done_line_fields() {
        let t = parse_line("- [x] PR レビュー ✅ 2026-12-13 list:Work").unwrap();
        assert!(t.done);
        assert_eq!(t.completed, Some(d(2026, 12, 13)));
        assert_eq!(t.list.as_deref(), Some("Work"));
    }

    #[test]
    fn numeric_hash_stays_in_title() {
        let t = parse_line("- [ ] Issue #12 を直す #dev").unwrap();
        assert_eq!(t.title, "Issue #12 を直す");
        assert_eq!(t.tags, vec!["dev"]);
    }

    #[test]
    fn accepts_variation_selector() {
        assert_eq!(parse_line("- [ ] a ⏫\u{FE0F}").unwrap().priority, Priority::P1);
    }

    #[test]
    fn non_task_lines_are_none() {
        for l in ["# 見出し", "", "メモ", "- 普通の箇条書き"] {
            assert_eq!(parse_line(l), None);
        }
    }

    #[test]
    fn formats_in_canonical_order() {
        let t = parse_line("- [ ] a #x postponed:2 📅 2026-12-15 🔼 🔁 every day").unwrap();
        assert_eq!(t.to_line(), "- [ ] a 🔼 📅 2026-12-15 🔁 every day #x postponed:2");
    }

    #[test]
    fn canonical_lines_round_trip() {
        for l in ["- [ ] a", "- [x] b 🔽 📅 2026-01-31 #t1 #t2 ✅ 2026-02-01 list:税金"] {
            assert_eq!(parse_line(l).unwrap().to_line(), l);
        }
    }

    #[test]
    fn stray_text_after_metadata_joins_title() {
        assert_eq!(parse_line("- [ ] a 📅 2026-12-15 b").unwrap().title, "a b");
    }
}
