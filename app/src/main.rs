mod input;
mod parse;
mod ui;
mod watch;

use gpui::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;
use myrtm_core::store::Store;
use std::path::PathBuf;

/// Data directory: first argument, then `MYRTM_DIR`, then `~/myrtm`.
fn resolve_data_dir(arg: Option<String>, env: Option<String>, home: Option<String>) -> PathBuf {
    arg.or(env)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(home.unwrap_or_default()).join("myrtm"))
}

fn data_dir() -> PathBuf {
    resolve_data_dir(
        std::env::args().nth(1),
        std::env::var("MYRTM_DIR").ok(),
        std::env::var("HOME").ok(),
    )
}

fn main() {
    let dir = data_dir();
    let store = match Store::open(&dir) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("myrtm: {}: {e:?}", dir.display());
            std::process::exit(1);
        }
    };
    application().run(move |cx: &mut App| {
        ui::bind_keys(cx);
        let bounds = Bounds::centered(None, size(px(900.), px(600.)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            move |window, cx| {
                let root = cx.new(|cx| ui::Root::new(store, &dir, cx));
                let focus = root.read(cx).focus.clone();
                window.focus(&focus, cx);
                root
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> Option<String> {
        Some(v.into())
    }

    #[test]
    fn data_dir_precedence() {
        assert_eq!(resolve_data_dir(s("/a"), s("/e"), s("/h")), PathBuf::from("/a"));
        assert_eq!(resolve_data_dir(None, s("/e"), s("/h")), PathBuf::from("/e"));
        assert_eq!(resolve_data_dir(None, None, s("/h")), PathBuf::from("/h/myrtm"));
    }
}
