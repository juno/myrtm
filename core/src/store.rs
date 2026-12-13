use crate::agents_md::AGENTS_MD;
use crate::recurrence::Recurrence;
use crate::task::{Task, parse_line};
use chrono::NaiveDate;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub struct Store {
    root: PathBuf,
}

pub struct TaskRef {
    pub list: String,
    pub line: String,
    pub task: Task,
}

pub struct ListFile {
    pub name: String,
    pub tasks: Vec<TaskRef>,
}

pub struct SweepReport {
    pub moved: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
    Conflict,
    NoSuchList(String),
}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        StoreError::Io(e)
    }
}

/// Write via a temp file in the same directory, then rename.
fn write_atomic(path: &Path, content: &str) -> Result<(), StoreError> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, content)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

/// Append one line, keeping whatever is already in the file (and ensuring a final newline).
fn append_line(path: &Path, line: &str) -> Result<(), StoreError> {
    let mut content = fs::read_to_string(path).or_else(|e| match e.kind() {
        ErrorKind::NotFound => Ok(String::new()),
        _ => Err(e),
    })?;
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str(line);
    content.push('\n');
    write_atomic(path, &content)
}

/// Read a list file; `None` if it vanished (e.g. Claude moved it) since we listed the directory.
fn read_opt(path: &Path) -> std::io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(c) => Ok(Some(c)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Write `new` only if the file still holds `snapshot`; false means someone else edited it.
/// (A tiny window remains between the re-read and the rename.)
fn write_if_unchanged(path: &Path, snapshot: &str, new: &str) -> Result<bool, StoreError> {
    if read_opt(path)?.as_deref() != Some(snapshot) {
        return Ok(false);
    }
    write_atomic(path, new)?;
    Ok(true)
}

/// Split on '\n' only, so `join("\n")` restores the file byte for byte
/// (including whether it ended with a newline).
fn lines_of(content: &str) -> Vec<&str> {
    content.split('\n').collect()
}

impl Store {
    pub fn open(root: impl Into<PathBuf>) -> Result<Store, StoreError> {
        let root = root.into();
        fs::create_dir_all(root.join("lists"))?;
        fs::create_dir_all(root.join("done"))?;
        let store = Store { root };
        let inbox = store.list_path("Inbox")?;
        if !inbox.exists() {
            fs::write(inbox, "")?;
        }
        let agents = store.root.join("AGENTS.md");
        if !agents.exists() {
            fs::write(agents, AGENTS_MD)?;
        }
        Ok(store)
    }

    fn list_path(&self, name: &str) -> Result<PathBuf, StoreError> {
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
            return Err(StoreError::NoSuchList(name.to_string()));
        }
        Ok(self.root.join("lists").join(format!("{name}.md")))
    }

    fn existing_list_path(&self, name: &str) -> Result<PathBuf, StoreError> {
        let p = self.list_path(name)?;
        if p.is_file() { Ok(p) } else { Err(StoreError::NoSuchList(name.to_string())) }
    }

    pub fn load(&self) -> Result<Vec<ListFile>, StoreError> {
        let mut lists = vec![];
        for entry in fs::read_dir(self.root.join("lists"))? {
            let path = entry?.path();
            if path.extension().and_then(|e| e.to_str()) != Some("md") || !path.is_file() {
                continue;
            }
            let Some(name) = path.file_stem().and_then(|s| s.to_str()).map(String::from) else {
                continue;
            };
            // Dotfiles (e.g. macOS `._*`) are not lists; neither are non-UTF-8 files.
            if name.starts_with('.') {
                continue;
            }
            let content = match read_opt(&path) {
                Ok(Some(c)) => c,
                Ok(None) => continue,
                Err(e) if e.kind() == ErrorKind::InvalidData => continue,
                Err(e) => return Err(e.into()),
            };
            let tasks = lines_of(&content)
                .into_iter()
                .filter_map(|l| {
                    Some(TaskRef { list: name.clone(), line: l.to_string(), task: parse_line(l)? })
                })
                .collect();
            lists.push(ListFile { name, tasks });
        }
        lists.sort_by(|a, b| (a.name != "Inbox", &a.name).cmp(&(b.name != "Inbox", &b.name)));
        Ok(lists)
    }

    pub fn add(&self, list: &str, task: &Task) -> Result<(), StoreError> {
        append_line(&self.existing_list_path(list)?, &task.to_line())
    }

    /// Rewrite the file with the first line equal to `r.line` replaced (or removed).
    fn rewrite_line(&self, r: &TaskRef, new: Option<&str>) -> Result<(), StoreError> {
        let path = self.existing_list_path(&r.list)?;
        let content = fs::read_to_string(&path)?;
        let mut lines = lines_of(&content);
        let i = lines.iter().position(|l| *l == r.line).ok_or(StoreError::Conflict)?;
        match new {
            Some(n) => lines[i] = n,
            None => {
                lines.remove(i);
            }
        }
        write_atomic(&path, &lines.join("\n"))
    }

    pub fn replace(&self, r: &TaskRef, new: Option<&Task>) -> Result<(), StoreError> {
        self.rewrite_line(r, new.map(Task::to_line).as_deref())
    }

    pub fn move_to(&self, r: &TaskRef, to_list: &str) -> Result<(), StoreError> {
        let target = self.existing_list_path(to_list)?;
        // Check the source line first so a conflict writes nothing.
        let src = fs::read_to_string(self.existing_list_path(&r.list)?)?;
        if !lines_of(&src).contains(&r.line.as_str()) {
            return Err(StoreError::Conflict);
        }
        // Append before removing: a crash in between duplicates the line instead of losing it.
        append_line(&target, &r.line)?;
        self.rewrite_line(r, None)
    }

    pub fn sweep(&self, today: NaiveDate) -> Result<SweepReport, StoreError> {
        let mut report = SweepReport { moved: 0, warnings: vec![] };
        for list in self.load()? {
            let path = self.list_path(&list.name)?;
            let Some(content) = read_opt(&path)? else { continue };
            let mut out: Vec<String> = vec![];
            let mut done_lines: Vec<(NaiveDate, String)> = vec![];
            for line in lines_of(&content) {
                let Some(task) = parse_line(line).filter(|t| t.done) else {
                    out.push(line.to_string());
                    continue;
                };
                let next = match (&task.recurrence, task.due) {
                    (None, _) => None,
                    (Some(rule), due) => match (Recurrence::parse(rule), due) {
                        (Some(rec), Some(due)) => Some(rec.next_after(due)),
                        _ => {
                            report.warnings.push(format!(
                                "{}: 「{}」の次の回を計算できないため、完了のまま残しました",
                                list.name, task.title
                            ));
                            out.push(line.to_string());
                            continue;
                        }
                    },
                };
                let completed = task.completed.unwrap_or(today);
                if let Some(due) = next {
                    out.push(
                        Task {
                            done: false,
                            due: Some(due),
                            postponed: 0,
                            completed: None,
                            list: None,
                            ..task.clone()
                        }
                        .to_line(),
                    );
                }
                let finished = Task { completed: Some(completed), list: Some(list.name.clone()), ..task };
                done_lines.push((completed, finished.to_line()));
            }
            if done_lines.is_empty() {
                continue;
            }
            // Edited since our snapshot (e.g. by Claude Code)? Skip; the next sweep retries.
            if read_opt(&path)?.as_deref() != Some(content.as_str()) {
                continue;
            }
            // Done file first: a crash or a late race duplicates a done line, never loses a task.
            for (date, line) in &done_lines {
                let file = self.root.join("done").join(format!("{}.md", date.format("%Y-%m")));
                append_line(&file, line)?;
            }
            if write_if_unchanged(&path, &content, &out.join("\n"))? {
                report.moved += done_lines.len();
            }
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn d(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn setup() -> (TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        (dir, store)
    }

    fn put(dir: &TempDir, rel: &str, content: &str) {
        fs::write(dir.path().join(rel), content).unwrap();
    }

    fn get(dir: &TempDir, rel: &str) -> String {
        fs::read_to_string(dir.path().join(rel)).unwrap_or_default()
    }

    fn find(store: &Store, list: &str, line: &str) -> TaskRef {
        store
            .load()
            .unwrap()
            .into_iter()
            .filter(|l| l.name == list)
            .flat_map(|l| l.tasks)
            .find(|t| t.line == line)
            .unwrap()
    }

    #[test]
    fn open_creates_layout() {
        let (dir, _store) = setup();
        assert!(dir.path().join("lists/Inbox.md").is_file());
        assert!(dir.path().join("done").is_dir());
        assert!(!get(&dir, "AGENTS.md").is_empty());
        put(&dir, "AGENTS.md", "custom");
        Store::open(dir.path()).unwrap();
        assert_eq!(get(&dir, "AGENTS.md"), "custom");
    }

    #[test]
    fn load_orders_inbox_first_and_reads_japanese_names() {
        let (dir, store) = setup();
        put(&dir, "lists/税金.md", "- [ ] a");
        put(&dir, "lists/Work.md", "- [ ] b");
        let names: Vec<String> = store.load().unwrap().into_iter().map(|l| l.name).collect();
        assert_eq!(names, ["Inbox", "Work", "税金"]);
    }

    #[test]
    fn replace_keeps_other_lines() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", "# メモ\n\n- [ ] a\nふつうの文\n- [ ] b");
        let r = find(&store, "Work", "- [ ] a");
        let mut new = r.task.clone();
        new.title = "a2".into();
        store.replace(&r, Some(&new)).unwrap();
        assert_eq!(get(&dir, "lists/Work.md"), "# メモ\n\n- [ ] a2\nふつうの文\n- [ ] b");
    }

    #[test]
    fn replace_conflicts_when_line_changed() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", "- [ ] a\n- [ ] b\n");
        let r = find(&store, "Work", "- [ ] a");
        put(&dir, "lists/Work.md", "- [ ] a 📅 2026-12-20\n- [ ] b\n");
        let mut new = r.task.clone();
        new.title = "a2".into();
        assert!(matches!(store.replace(&r, Some(&new)), Err(StoreError::Conflict)));
        assert_eq!(get(&dir, "lists/Work.md"), "- [ ] a 📅 2026-12-20\n- [ ] b\n");
    }

    #[test]
    fn read_opt_returns_none_for_vanished_file() {
        let (dir, _store) = setup();
        assert_eq!(read_opt(&dir.path().join("lists/Gone.md")).unwrap(), None);
        put(&dir, "lists/Here.md", "x");
        assert_eq!(read_opt(&dir.path().join("lists/Here.md")).unwrap(), Some("x".into()));
    }

    #[test]
    fn move_conflicts_when_source_line_changed_and_writes_nothing() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", "- [ ] a\n- [ ] b\n");
        let r = find(&store, "Work", "- [ ] a");
        put(&dir, "lists/Work.md", "- [ ] a 📅 2026-12-20\n- [ ] b\n");
        assert!(matches!(store.move_to(&r, "Inbox"), Err(StoreError::Conflict)));
        assert_eq!(get(&dir, "lists/Work.md"), "- [ ] a 📅 2026-12-20\n- [ ] b\n");
        assert_eq!(get(&dir, "lists/Inbox.md"), "");
    }

    #[test]
    fn delete_and_move() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", "- [ ] a\n- [ ] b\n- [ ] c\n");
        store.replace(&find(&store, "Work", "- [ ] a"), None).unwrap();
        assert_eq!(get(&dir, "lists/Work.md"), "- [ ] b\n- [ ] c\n");
        store.move_to(&find(&store, "Work", "- [ ] b"), "Inbox").unwrap();
        assert_eq!(get(&dir, "lists/Work.md"), "- [ ] c\n");
        assert_eq!(get(&dir, "lists/Inbox.md"), "- [ ] b\n");
    }

    #[test]
    fn sweep_moves_done_task_to_monthly_file() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", "- [ ] a\n- [x] b #t postponed:2");
        let report = store.sweep(d(2026, 12, 13)).unwrap();
        assert_eq!(report.moved, 1);
        assert_eq!(get(&dir, "lists/Work.md"), "- [ ] a");
        assert_eq!(get(&dir, "done/2026-12.md"), "- [x] b #t postponed:2 ✅ 2026-12-13 list:Work\n");
    }

    #[test]
    fn sweep_uses_existing_completion_date() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", "- [x] b ✅ 2026-11-30\n");
        store.sweep(d(2026, 12, 13)).unwrap();
        assert_eq!(get(&dir, "done/2026-11.md"), "- [x] b ✅ 2026-11-30 list:Work\n");
        assert_eq!(get(&dir, "done/2026-12.md"), "");
    }

    const RECURRING: &str = "- [ ] a\n- [x] ゴミ出し ⏫ 📅 2026-12-01 🔁 every day #家 postponed:3\n- [ ] c";
    const REGENERATED: &str = "- [ ] a\n- [ ] ゴミ出し ⏫ 📅 2026-12-02 🔁 every day #家\n- [ ] c";
    const DONE_LINE: &str =
        "- [x] ゴミ出し ⏫ 📅 2026-12-01 🔁 every day #家 postponed:3 ✅ 2026-12-13 list:Work\n";

    #[test]
    fn sweep_regenerates_recurring_task_in_place() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", RECURRING);
        assert_eq!(store.sweep(d(2026, 12, 13)).unwrap().moved, 1);
        assert_eq!(get(&dir, "lists/Work.md"), REGENERATED);
        assert_eq!(get(&dir, "done/2026-12.md"), DONE_LINE);
    }

    #[test]
    fn sweep_is_idempotent() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", RECURRING);
        store.sweep(d(2026, 12, 13)).unwrap();
        let report = store.sweep(d(2026, 12, 13)).unwrap();
        assert_eq!(report.moved, 0);
        assert_eq!(get(&dir, "lists/Work.md"), REGENERATED);
        assert_eq!(get(&dir, "done/2026-12.md"), DONE_LINE);
    }

    #[test]
    fn load_and_sweep_ignore_stray_entries() {
        let (dir, store) = setup();
        put(&dir, "lists/.foo.md", "- [ ] hidden");
        fs::write(dir.path().join("lists/._Work.md"), [0xff, 0xfe, 0x00, 0x80]).unwrap();
        fs::create_dir(dir.path().join("lists/x.md")).unwrap();
        fs::write(dir.path().join("lists/bad.md"), [0xff, 0xfe]).unwrap();
        put(&dir, "lists/Work.md", "- [x] b");
        let names: Vec<String> = store.load().unwrap().into_iter().map(|l| l.name).collect();
        assert_eq!(names, ["Inbox", "Work"]);
        assert_eq!(store.sweep(d(2026, 12, 13)).unwrap().moved, 1);
        assert_eq!(get(&dir, "lists/.foo.md"), "- [ ] hidden");
    }

    #[test]
    fn write_if_unchanged_skips_when_file_changed() {
        let (dir, _store) = setup();
        let path = dir.path().join("lists/Work.md");
        fs::write(&path, "edited by claude").unwrap();
        assert!(!write_if_unchanged(&path, "snapshot", "new").unwrap());
        assert_eq!(get(&dir, "lists/Work.md"), "edited by claude");
        assert!(write_if_unchanged(&path, "edited by claude", "new").unwrap());
        assert_eq!(get(&dir, "lists/Work.md"), "new");
    }

    #[test]
    fn sweep_leaves_uncomputable_recurrence_with_warning() {
        let (dir, store) = setup();
        let content = "- [x] x 🔁 every 2 months 📅 2026-12-01\n- [x] y 🔁 every day\n";
        put(&dir, "lists/Work.md", content);
        let report = store.sweep(d(2026, 12, 13)).unwrap();
        assert_eq!(report.moved, 0);
        assert_eq!(report.warnings.len(), 2);
        assert_eq!(get(&dir, "lists/Work.md"), content);
        assert_eq!(get(&dir, "done/2026-12.md"), "");
    }

    /// Every file under the data dir with its bytes and mtime.
    fn snapshot(dir: &TempDir) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
        let mut out = vec![];
        for sub in ["", "lists", "done"] {
            for e in fs::read_dir(dir.path().join(sub)).unwrap() {
                let p = e.unwrap().path();
                if p.is_file() {
                    out.push((p.clone(), fs::read(&p).unwrap(), fs::metadata(&p).unwrap().modified().unwrap()));
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn sweep_without_finished_tasks_writes_nothing() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", "- [ ] a\n# メモ\n");
        put(&dir, "lists/Home.md", "- [x] y 🔁 every day\n");
        put(&dir, "done/2026-12.md", "- [x] old ✅ 2026-12-01 list:Work\n");
        let before = snapshot(&dir);
        std::thread::sleep(std::time::Duration::from_millis(20));
        store.sweep(d(2026, 12, 13)).unwrap();
        store.load().unwrap();
        assert_eq!(snapshot(&dir), before);
    }

    #[test]
    fn sweep_repeats_warning_while_task_stays() {
        let (dir, store) = setup();
        put(&dir, "lists/Work.md", "- [x] y 🔁 every day\n");
        let first = store.sweep(d(2026, 12, 13)).unwrap().warnings;
        let second = store.sweep(d(2026, 12, 13)).unwrap().warnings;
        assert_eq!(first.len(), 1);
        assert_eq!(second, first);
    }
}
