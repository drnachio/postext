//! What a run prints for a reader. Everything but data goes to stderr.
use std::sync::atomic::{AtomicBool, Ordering};

static COLOR: AtomicBool = AtomicBool::new(false);

/// Follows `--color`, or else the environment and the terminal.
pub fn set_color(asked: Option<bool>) {
    let set = |name| std::env::var(name).ok();
    let on = asked.unwrap_or_else(|| {
        if set("NO_COLOR").is_some_and(|v| !v.is_empty()) {
            false
        } else if set("FORCE_COLOR").is_some_and(|v| v != "0") {
            true
        } else {
            std::io::IsTerminal::is_terminal(&std::io::stderr())
        }
    });
    COLOR.store(on, Ordering::Relaxed);
}

fn paint(open: u8, close: u8, text: &str) -> String {
    if COLOR.load(Ordering::Relaxed) { format!("\x1b[{open}m{text}\x1b[{close}m") } else { text.to_owned() }
}
pub fn bold(text: &str) -> String {
    paint(1, 22, text)
}
pub fn dim(text: &str) -> String {
    paint(2, 22, text)
}
pub fn red(text: &str) -> String {
    paint(31, 39, text)
}
pub fn yellow(text: &str) -> String {
    paint(33, 39, text)
}
pub fn green(text: &str) -> String {
    paint(32, 39, text)
}
pub fn cyan(text: &str) -> String {
    paint(36, 39, text)
}

/// A number of things: `1 page`, `2 pages`.
pub fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

pub fn size(bytes: u64) -> String {
    let n = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", n / 1024.)
    } else {
        format!("{:.1} MB", n / 1024. / 1024.)
    }
}
