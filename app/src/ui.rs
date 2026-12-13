use crate::input::{self, TextInput};
use crate::parse::{check_round_trip, cycle_index, parse_due_input, parse_recurrence_input, parse_tags_input, parse_title_input};
use crate::watch;
use chrono::{Local, NaiveDate};
use gpui::{
    Action, App, Context, Entity, FocusHandle, Hsla, KeyBinding, ScrollHandle, SharedString, Window,
    actions, div, prelude::*, px, rgb,
};
use myrtm_core::ops::postpone;
use myrtm_core::smart_add::{SmartAddError, parse_smart_add};
use myrtm_core::store::{ListFile, Store, StoreError, TaskRef};
use myrtm_core::task::{Priority, Task};
use myrtm_core::view::{View, count_for, tasks_for};
use notify::RecommendedWatcher;
use std::path::Path;

actions!(
    myrtm,
    [
        Next, Prev, GoToday, GoPostponed, NextList, PrevList, Quit, Complete, Postpone, DeleteTask, Confirm, Cancel
    ]
);

/// `g 1`..`g 9`: jump to the n-th list (0-based index).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = myrtm, no_json)]
pub struct GoList(pub usize);

/// `1`..`4`: set the selected task's priority.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = myrtm, no_json)]
pub struct SetPriority(pub Priority);

/// `t` `d` `s` `r` `f` `m`: open the input box for that purpose.
#[derive(Clone, Copy, PartialEq, Action)]
#[action(namespace = myrtm, no_json)]
pub enum Edit {
    Add,
    Due,
    Tags,
    Title,
    Recurrence,
    Move,
}

impl Edit {
    fn label(self) -> &'static str {
        match self {
            Edit::Add => "追加",
            Edit::Due => "期限",
            Edit::Tags => "タグ",
            Edit::Title => "タイトル",
            Edit::Recurrence => "繰り返し",
            Edit::Move => "移動先",
        }
    }
}

const CONTEXT: &str = "Root";
const CONFLICT: &str = "ファイルが外部で変更されたので読み直しました";

pub fn bind_keys(cx: &mut App) {
    let ctx = Some(CONTEXT);
    let mut keys = vec![
        KeyBinding::new("j", Next, ctx),
        KeyBinding::new("k", Prev, ctx),
        KeyBinding::new("g t", GoToday, ctx),
        KeyBinding::new("g p", GoPostponed, ctx),
        KeyBinding::new("g ]", NextList, ctx),
        KeyBinding::new("g [", PrevList, ctx),
        KeyBinding::new("q", Quit, ctx),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("t", Edit::Add, ctx),
        KeyBinding::new("d", Edit::Due, ctx),
        KeyBinding::new("s", Edit::Tags, ctx),
        KeyBinding::new("r", Edit::Title, ctx),
        KeyBinding::new("f", Edit::Recurrence, ctx),
        KeyBinding::new("m", Edit::Move, ctx),
        KeyBinding::new("c", Complete, ctx),
        KeyBinding::new("p", Postpone, ctx),
        KeyBinding::new("1", SetPriority(Priority::P1), ctx),
        KeyBinding::new("2", SetPriority(Priority::P2), ctx),
        KeyBinding::new("3", SetPriority(Priority::P3), ctx),
        KeyBinding::new("4", SetPriority(Priority::None), ctx),
        KeyBinding::new("delete", DeleteTask, ctx),
        KeyBinding::new("backspace", DeleteTask, ctx),
        KeyBinding::new("enter", Confirm, Some(input::CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(input::CONTEXT)),
    ];
    const GO: [&str; 9] = ["g 1", "g 2", "g 3", "g 4", "g 5", "g 6", "g 7", "g 8", "g 9"];
    keys.extend(GO.iter().enumerate().map(|(i, k)| KeyBinding::new(k, GoList(i), ctx)));
    cx.bind_keys(keys);
    input::bind_keys(cx);
    cx.on_action(|_: &Quit, cx| cx.quit());
}

fn smart_add_error(e: SmartAddError) -> String {
    match e {
        SmartAddError::EmptyTitle => "タイトルが空です".into(),
        SmartAddError::BadDate(d) => format!("日付が読めません: {d}"),
        SmartAddError::UnknownRecurrence(r) => format!("繰り返しが読めません: {r}"),
        SmartAddError::RecurrenceWithoutDue => "繰り返しには期限が必要です".into(),
    }
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

pub struct Root {
    pub store: Store,
    pub lists: Vec<ListFile>,
    pub view: View,
    pub selected: usize,
    pub warnings: Vec<String>,
    pub focus: FocusHandle,
    scroll: ScrollHandle,
    input: Entity<TextInput>,
    /// The open input box: its purpose and the task it edits (captured when it opened).
    editing: Option<(Edit, Option<TaskRef>)>,
    /// Input error or the conflict notice, shown at the bottom.
    message: Option<String>,
    _watcher: Option<RecommendedWatcher>,
}

impl Root {
    pub fn new(store: Store, dir: &Path, cx: &mut Context<Self>) -> Self {
        let mut root = Root {
            store,
            lists: vec![],
            view: View::List("Inbox".into()),
            selected: 0,
            warnings: vec![],
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            input: cx.new(TextInput::new),
            editing: None,
            message: None,
            _watcher: None,
        };
        root.reload(cx);
        match watch::start(dir, cx) {
            Ok(w) => root._watcher = Some(w),
            Err(e) => root.warnings.push(format!("ファイルの監視を始められません: {e}")),
        }
        root
    }

    /// Sweep finished tasks, re-read all lists, keep the selection in range, redraw.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let today = today();
        let was = self.visible().get(self.selected).map(|r| (r.list.clone(), r.line.clone()));
        self.warnings.clear();
        match self.store.sweep(today) {
            Ok(report) => self.warnings = report.warnings,
            Err(e) => self.warnings.push(format!("完了タスクの移動に失敗: {e:?}")),
        }
        match self.store.load() {
            Ok(lists) => self.lists = lists,
            Err(e) => self.warnings.push(format!("読み込みに失敗: {e:?}")),
        }
        if let View::List(name) = &self.view
            && !self.lists.iter().any(|l| &l.name == name)
        {
            self.view = View::List("Inbox".into());
        }
        // Keep the same task selected if it still exists; otherwise stay at the same index.
        let same = was.and_then(|(list, line)| {
            self.visible().iter().position(|r| r.list == list && r.line == line)
        });
        self.select(same.unwrap_or(self.selected));
        cx.notify();
    }

    fn visible(&self) -> Vec<&TaskRef> {
        tasks_for(&self.view, &self.lists, today())
    }

    fn select(&mut self, i: usize) {
        self.selected = i.min(self.visible().len().saturating_sub(1));
        self.scroll.scroll_to_item(self.selected);
    }

    fn show(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        self.select(0);
        cx.notify();
    }

    fn next(&mut self, _: &Next, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.selected + 1);
        cx.notify();
    }

    fn prev(&mut self, _: &Prev, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.selected.saturating_sub(1));
        cx.notify();
    }

    fn go_today(&mut self, _: &GoToday, _: &mut Window, cx: &mut Context<Self>) {
        self.show(View::Today, cx);
    }

    fn go_postponed(&mut self, _: &GoPostponed, _: &mut Window, cx: &mut Context<Self>) {
        self.show(View::Postponed, cx);
    }

    fn cycle_list(&mut self, delta: isize, cx: &mut Context<Self>) {
        let cur = self.lists.iter().position(|l| self.view == View::List(l.name.clone()));
        if let Some(i) = cycle_index(cur, self.lists.len(), delta) {
            self.show(View::List(self.lists[i].name.clone()), cx);
        }
    }

    fn next_list(&mut self, _: &NextList, _: &mut Window, cx: &mut Context<Self>) {
        self.cycle_list(1, cx);
    }

    fn prev_list(&mut self, _: &PrevList, _: &mut Window, cx: &mut Context<Self>) {
        self.cycle_list(-1, cx);
    }

    fn go_list(&mut self, a: &GoList, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(name) = self.lists.get(a.0).map(|l| l.name.clone()) {
            self.show(View::List(name), cx);
        }
    }

    fn selected_ref(&self) -> Option<TaskRef> {
        let r = self.visible().get(self.selected).copied()?;
        Some(TaskRef { list: r.list.clone(), line: r.line.clone(), task: r.task.clone() })
    }

    /// Write, then reload. A conflict has written nothing: it reloads and shows the notice.
    fn write(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&Store) -> Result<(), StoreError>) -> Result<(), String> {
        let res = f(&self.store);
        self.reload(cx);
        match res {
            Ok(()) => Ok(()),
            Err(StoreError::Conflict) => {
                self.message = Some(CONFLICT.into());
                Ok(())
            }
            Err(StoreError::NoSuchList(name)) => Err(format!("リスト「{name}」はありません")),
            Err(e) => Err(format!("書き込みに失敗: {e:?}")),
        }
    }

    /// Replace the selected task (or delete it with `None`).
    fn replace_selected(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&Task) -> Option<Task>) {
        self.message = None;
        let Some(r) = self.selected_ref() else { return };
        let new = f(&r.task);
        if let Err(e) = self.write(cx, |s| s.replace(&r, new.as_ref())) {
            self.message = Some(e);
        }
    }

    fn complete(&mut self, _: &Complete, _: &mut Window, cx: &mut Context<Self>) {
        // reload sweeps it into done/ (and spawns the next one if it recurs).
        self.replace_selected(cx, |t| Some(Task { done: true, ..t.clone() }));
    }

    fn postpone(&mut self, _: &Postpone, _: &mut Window, cx: &mut Context<Self>) {
        self.replace_selected(cx, |t| Some(postpone(t, today())));
    }

    fn set_priority(&mut self, a: &SetPriority, _: &mut Window, cx: &mut Context<Self>) {
        self.replace_selected(cx, |t| Some(Task { priority: a.0, ..t.clone() }));
    }

    fn delete_task(&mut self, _: &DeleteTask, _: &mut Window, cx: &mut Context<Self>) {
        self.replace_selected(cx, |_| None);
    }

    fn open_input(&mut self, edit: &Edit, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.selected_ref();
        let initial = match (edit, &target) {
            (Edit::Add, _) => String::new(),
            (_, None) => return,
            (Edit::Due, Some(r)) => r.task.due.map(|d| d.to_string()).unwrap_or_default(),
            (Edit::Tags, Some(r)) => r.task.tags.iter().map(|t| format!("#{t}")).collect::<Vec<_>>().join(" "),
            (Edit::Title, Some(r)) => r.task.title.clone(),
            (Edit::Recurrence, Some(r)) => r.task.recurrence.clone().unwrap_or_default(),
            (Edit::Move, Some(_)) => String::new(),
        };
        self.message = None;
        self.editing = Some((*edit, target));
        self.input.update(cx, |i, cx| i.set_text(&initial, cx));
        window.focus(&self.input.read(cx).focus.clone(), cx);
        cx.notify();
    }

    fn close_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = None;
        self.input.update(cx, |i, cx| i.set_text("", cx));
        window.focus(&self.focus.clone(), cx);
        cx.notify();
    }

    fn cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        self.message = None;
        self.close_input(window, cx);
    }

    /// Enter: apply the input. On error, show it and keep the input as typed.
    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        let Some((edit, target)) = self.editing.take() else { return };
        let text = self.input.read(cx).text().to_string();
        self.message = None;
        match self.submit(edit, target.as_ref(), &text, cx) {
            Ok(()) => self.close_input(window, cx),
            Err(e) => {
                self.message = Some(e);
                self.editing = Some((edit, target));
                cx.notify();
            }
        }
    }

    fn submit(&mut self, edit: Edit, target: Option<&TaskRef>, text: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let today = today();
        if edit == Edit::Add {
            let task = parse_smart_add(text, today).map_err(smart_add_error)?;
            check_round_trip(&task)?;
            let list = match &self.view {
                View::List(name) => name.clone(),
                _ => "Inbox".into(),
            };
            return self.write(cx, |s| s.add(&list, &task));
        }
        let Some(r) = target else { return Ok(()) };
        let t = &r.task;
        let new = match edit {
            Edit::Due => {
                let due = parse_due_input(text, today)?;
                if due.is_none() && t.recurrence.is_some() {
                    return Err("繰り返しには期限が必要です".into());
                }
                Task { due, ..t.clone() }
            }
            Edit::Tags => Task { tags: parse_tags_input(text), ..t.clone() },
            Edit::Title => Task { title: parse_title_input(text)?, ..t.clone() },
            Edit::Recurrence => Task { recurrence: parse_recurrence_input(text, t.due.is_some())?, ..t.clone() },
            Edit::Move => return self.write(cx, |s| s.move_to(r, text.trim())),
            Edit::Add => unreachable!("handled above"),
        };
        self.write(cx, |s| s.replace(r, Some(&new)))
    }
}

fn view_title(view: &View) -> String {
    match view {
        View::List(name) => name.clone(),
        View::Today => "Today".into(),
        View::Postponed => "延期10+".into(),
    }
}

const FG: u32 = 0xe6e6e6;
const DIM: u32 = 0x8a8a8a;
const SELECTED: u32 = 0x3a4a6a;
const OVERDUE: u32 = 0xff6b6b;

fn sidebar_row(label: String, count: usize, active: bool) -> impl IntoElement {
    div()
        .flex()
        .justify_between()
        .px_2()
        .py_0p5()
        .rounded_sm()
        .when(active, |d| d.bg(rgb(SELECTED)))
        .child(label)
        .child(div().text_color(rgb(DIM)).child(count.to_string()))
}

fn task_row(r: &TaskRef, today: NaiveDate, selected: bool) -> impl IntoElement {
    let t = &r.task;
    let prio = match t.priority {
        Priority::P1 => "!1",
        Priority::P2 => "!2",
        Priority::P3 => "!3",
        Priority::None => "",
    };
    let color: Hsla = if t.due.is_some_and(|d| d < today) { rgb(OVERDUE).into() } else { rgb(FG).into() };
    let mut meta: Vec<String> = vec![];
    if let Some(d) = t.due {
        meta.push(d.format("%m/%d").to_string());
    }
    meta.extend(t.tags.iter().map(|tag| format!("#{tag}")));
    if t.recurrence.is_some() {
        meta.push("↻".into());
    }
    if t.postponed > 0 {
        meta.push(format!("延期{}", t.postponed));
    }
    div()
        .flex()
        .gap_3()
        .px_2()
        .py_0p5()
        .rounded_sm()
        .text_color(color)
        .when(selected, |d| d.bg(rgb(SELECTED)))
        .child(div().w(px(24.)).child(prio))
        .child(div().flex_1().child(SharedString::from(t.title.clone())))
        .child(div().child(meta.join("  ")))
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let today = today();
        let tasks = self.visible();
        let list_rows = self.lists.iter().map(|l| {
            let v = View::List(l.name.clone());
            sidebar_row(l.name.clone(), count_for(&v, &self.lists, today), self.view == v)
        });
        let smart_rows = [View::Today, View::Postponed].map(|v| {
            sidebar_row(view_title(&v), count_for(&v, &self.lists, today), self.view == v)
        });

        // The input box sits outside the `Root` key context, so task keys can't fire while typing.
        let bottom = div()
            .when_some(self.editing.as_ref(), |d, (edit, _)| {
                d.child(
                    div()
                        .flex()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .border_t_1()
                        .border_color(rgb(0x333333))
                        .child(div().text_color(rgb(DIM)).child(edit.label()))
                        .child(self.input.clone()),
                )
            })
            .when_some(self.message.clone(), |d, m| d.child(div().px_2().py_1().text_color(rgb(0xffd479)).child(m)));
        let main = div()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::next))
            .on_action(cx.listener(Self::prev))
            .on_action(cx.listener(Self::go_today))
            .on_action(cx.listener(Self::go_postponed))
            .on_action(cx.listener(Self::go_list))
            .on_action(cx.listener(Self::next_list))
            .on_action(cx.listener(Self::prev_list))
            .on_action(cx.listener(Self::open_input))
            .on_action(cx.listener(Self::complete))
            .on_action(cx.listener(Self::postpone))
            .on_action(cx.listener(Self::set_priority))
            .on_action(cx.listener(Self::delete_task))
            .flex_1()
            .min_h_0()
            .flex()
            .child(
                div()
                    .w(px(200.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .p_2()
                    .gap_0p5()
                    .border_r_1()
                    .border_color(rgb(0x333333))
                    .children(list_rows)
                    .child(div().my_1().h(px(1.)).bg(rgb(0x333333)))
                    .children(smart_rows),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .p_2()
                    .gap_1()
                    .child(div().px_2().text_lg().child(view_title(&self.view)))
                    .children(self.warnings.iter().map(|w| {
                        div().px_2().py_1().bg(rgb(0x4a3b10)).text_color(rgb(0xffd479)).child(w.clone())
                    }))
                    .child(div().h(px(1.)).bg(rgb(0x333333)))
                    .child(
                        div()
                            .id("tasks")
                            .flex_1()
                            .flex()
                            .flex_col()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .children(
                                tasks.iter().enumerate().map(|(i, r)| task_row(r, today, i == self.selected)),
                            ),
                    ),
            );
        div()
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(Self::cancel))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x1e1e1e))
            .text_color(rgb(FG))
            .text_sm()
            .child(main)
            .child(bottom)
    }
}
