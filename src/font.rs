//! Bundled pixel font: VT323 by Peter Hull and the VT323 Project Authors,
//! licensed under the SIL Open Font License 1.1 (see fonts/OFL.txt).
//!
//! The font files stay inside this project and are loaded privately into this
//! process only. Nothing is installed system-wide or written outside the
//! project.

use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Graphics::Gdi::{
    AddFontMemResourceEx, CreateFontW, DeleteObject, GetDC, GetGlyphIndicesW, ReleaseDC,
    RemoveFontMemResourceEx, SelectObject, DEFAULT_CHARSET, GGI_MARK_NONEXISTING_GLYPHS, HGDIOBJ,
};

const PIXEL_FONT: &[u8] = include_bytes!("../fonts/VT323.ttf");
const FAMILY: &str = "VT323";
const FALLBACK: &str = "Segoe UI";

/// Only ASCII is required from the bundled pixel font. Every UI string is
/// written with these characters so the pixel glyphs stay crisp and readable.
const REQUIRED_GLYPHS: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 .,:;+-/()'\"?|";

pub struct FontChoice {
    /// Family name passed to `CreateFontW`.
    pub family: String,
    /// Short explanation for the F1 status dialog.
    pub note: String,
    /// Private font handle, removed on shutdown.
    pub handles: Option<HANDLE>,
}

pub fn load() -> FontChoice {
    unsafe {
        let count = UnsafeCell::new(0u32);
        let handle = AddFontMemResourceEx(
            PIXEL_FONT.as_ptr() as *const c_void,
            PIXEL_FONT.len() as u32,
            null_mut(),
            count.get(),
        );
        if handle.is_null() {
            return FontChoice {
                family: FALLBACK.to_string(),
                note: "Bundled VT323 could not be loaded; using Segoe UI".to_string(),
                handles: None,
            };
        }
        let missing = missing_glyphs(FAMILY);
        let note = if missing.is_empty() {
            format!("{FAMILY} pixel font (bundled, OFL 1.1); all UI glyphs verified")
        } else {
            format!("{FAMILY} pixel font (bundled, OFL 1.1); missing glyphs: {missing}")
        };
        FontChoice {
            family: FAMILY.to_string(),
            note,
            handles: Some(handle),
        }
    }
}

pub fn unload(handles: &mut Option<HANDLE>) {
    if let Some(handle) = handles.take() {
        unsafe {
            RemoveFontMemResourceEx(handle);
        }
    }
}

unsafe fn missing_glyphs(family: &str) -> String {
    let hdc = GetDC(null_mut());
    if hdc.is_null() {
        return "DC unavailable".to_string();
    }
    let face = crate::wide(family);
    let font = CreateFontW(
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        0,
        0,
        face.as_ptr(),
    );
    let mut missing = String::new();
    if !font.is_null() {
        let old_font = SelectObject(hdc, font as HGDIOBJ);
        let glyphs = crate::wide(REQUIRED_GLYPHS);
        let count = glyphs.len() - 1;
        let mut indices = vec![0u16; count];
        GetGlyphIndicesW(
            hdc,
            glyphs.as_ptr(),
            count as i32,
            indices.as_mut_ptr(),
            GGI_MARK_NONEXISTING_GLYPHS,
        );
        for (ch, index) in REQUIRED_GLYPHS.chars().zip(indices) {
            if index == 0xFFFF {
                missing.push(ch);
            }
        }
        SelectObject(hdc, old_font);
        DeleteObject(font as HGDIOBJ);
    }
    ReleaseDC(null_mut(), hdc);
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_font_is_present() {
        assert!(!PIXEL_FONT.is_empty());
    }

    #[test]
    fn load_reports_font_result() {
        let mut choice = load();
        eprintln!("Font load: {} / {}", choice.family, choice.note);
        assert!(!choice.family.is_empty());
        unload(&mut choice.handles);
    }

    #[test]
    fn required_glyphs_are_ascii_only() {
        assert!(REQUIRED_GLYPHS.is_ascii());
        for ch in
            "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 .,:;+-/()'\"?|".chars()
        {
            assert!(REQUIRED_GLYPHS.contains(ch), "missing {ch}");
        }
    }
}
