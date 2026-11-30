#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod font;
mod search;
mod startup;
mod ui;

/// NUL-terminated UTF-16 for Win32 calls.
pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn main() {
    let hidden = std::env::args_os().skip(1).any(|arg| arg == "--hidden");
    ui::run(hidden);
}
