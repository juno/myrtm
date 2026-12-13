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

fn priority_of(tok: &str) -> Option<Priority> {
    match tok {
        "⏫" => Some(Priority::P1),
        "🔼" => Some(Priority::P2),
        "🔽" => Some(Priority::P3),
        _ => None,
    }
}

/// `#` followed by at least one non-digit char (so `#12` stays in the title).
pub(crate) fn tag_of(tok: &str) -> Option<&str> {
    let name = tok.strip_prefix('#')?;
    name.chars().any(|c| !c.is_ascii_digit()).then_some(name)
}

fn postponed_of(tok: &str) -> Option<u32> {
    tok.strip_prefix("postponed:")?.parse().ok()
}

fn list_of(tok: &str) -> Option<&str> {
    tok.strip_prefix("list:").filter(|s| !s.is_empty())
}

fn is_marker(tok: &str) -> bool {
    priority_of(tok).is_some()
        || matches!(tok, "📅" | "✅" | "🔁")
        || tag_of(tok).is_some()
        || postponed_of(tok).is_some()
        || list_of(tok).is_some()
}

pub fn parse_line(line: &str) -> Option<Task> {
    let (done, rest) = if let Some(r) = line.strip_prefix("- [ ] ") {
        (false, r)
    } else {
        (true, line.strip_prefix("- [x] ")?)
    };
    let toks: Vec<String> = rest
        .split_whitespace()
        .map(|t| t.replace('\u{FE0F}', ""))
        .filter(|t| !t.is_empty())
        .collect();

    let mut task = Task {
        done,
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
        let tok = toks[i].as_str();
        i += 1;
        if let Some(p) = priority_of(tok) {
            task.priority = p;
        } else if tok == "📅" || tok == "✅" {
            let date = toks.get(i).and_then(|s| s.parse::<NaiveDate>().ok());
            match date {
                Some(d) => {
                    if tok == "📅" { task.due = Some(d) } else { task.completed = Some(d) }
                    i += 1;
                }
                None => title.push(tok),
            }
        } else if tok == "🔁" {
            let start = i;
            while i < toks.len() && !is_marker(&toks[i]) {
                i += 1;
            }
            if i > start {
                task.recurrence = Some(toks[start..i].join(" "));
            }
        } else if let Some(t) = tag_of(tok) {
            task.tags.push(t.to_string());
        } else if let Some(n) = postponed_of(tok) {
            task.postponed = n;
        } else if let Some(l) = list_of(tok) {
            task.list = Some(l.to_string());
        } else {
            title.push(tok);
        }
    }
    task.title = title.join(" ");
    Some(task)
}

impl Task {
    pub fn to_line(&self) -> String {
        let mut parts = vec![format!("- [{}]", if self.done { 'x' } else { ' ' })];
        if !self.title.is_empty() {
            parts.push(self.title.clone());
        }
        match self.priority {
            Priority::P1 => parts.push("⏫".into()),
            Priority::P2 => parts.push("🔼".into()),
            Priority::P3 => parts.push("🔽".into()),
            Priority::None => {}
        }
        if let Some(d) = self.due {
            parts.push(format!("📅 {d}"));
        }
        if let Some(r) = &self.recurrence {
            parts.push(format!("🔁 {r}"));
        }
        parts.extend(self.tags.iter().map(|t| format!("#{t}")));
        if self.postponed > 0 {
            parts.push(format!("postponed:{}", self.postponed));
        }
        if let Some(d) = self.completed {
            parts.push(format!("✅ {d}"));
        }
        if let Some(l) = &self.list {
            parts.push(format!("list:{l}"));
        }
        parts.join(" ")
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
