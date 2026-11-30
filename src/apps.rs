//! Read-only application discovery from the Windows Start Menu.
//!
//! Only shortcut files are enumerated. Nothing is written, indexed, watched or
//! polled; a scan happens on demand and is bounded in depth and item count.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

const MAX_APPS: usize = 1_000;
const MAX_DEPTH: usize = 8;
const MAX_ENTRIES: usize = 6_000;

pub struct AppEntry {
    pub name: String,
    /// Lowercased name, used for deduplication and session recency.
    pub key: String,
    /// Argument passed to `ShellExecuteW`.
    pub target: String,
    pub group: String,
    pub icon: HICON,
    pub icon_tried: bool,
    icon_source: Option<PathBuf>,
}

impl AppEntry {
    fn new(name: String, target: String, group: String, icon_source: Option<PathBuf>) -> Self {
        Self {
            key: name.to_lowercase(),
            name,
            target,
            group,
            icon: std::ptr::null_mut(),
            icon_tried: false,
            icon_source,
        }
    }
}

/// Scans both Start Menu roots (per-user first, then all-users) plus a couple
/// of built-in entries. Duplicate display names keep the per-user shortcut.
pub fn scan() -> Vec<AppEntry> {
    let mut apps = Vec::new();
    let mut seen = HashSet::new();

    add_builtins(&mut apps, &mut seen);
    for root in roots() {
        walk(&root, &mut apps, &mut seen);
    }
    apps
}

fn roots() -> Vec<PathBuf> {
    let mut roots = Vec::with_capacity(2);
    if let Some(appdata) = std::env::var_os("APPDATA") {
        roots.push(
            PathBuf::from(appdata)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Some(program_data) = std::env::var_os("ProgramData") {
        roots.push(
            PathBuf::from(program_data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    roots
}

fn add_builtins(apps: &mut Vec<AppEntry>, seen: &mut HashSet<String>) {
    let system_root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let settings_icon = system_root
        .join("ImmersiveControlPanel")
        .join("SystemSettings.exe");
    let task_manager = system_root.join("System32").join("Taskmgr.exe");

    push_unique(
        apps,
        seen,
        "Settings".to_string(),
        "ms-settings:".to_string(),
        "System".to_string(),
        settings_icon.exists().then_some(settings_icon),
    );
    push_unique(
        apps,
        seen,
        "Task Manager".to_string(),
        task_manager.to_string_lossy().into_owned(),
        "System".to_string(),
        task_manager.exists().then_some(task_manager),
    );
}

fn walk(root: &Path, apps: &mut Vec<AppEntry>, seen: &mut HashSet<String>) {
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut entries = 0usize;

    while let Some((directory, depth)) = stack.pop() {
        if depth > MAX_DEPTH || apps.len() >= MAX_APPS || entries >= MAX_ENTRIES {
            break;
        }
        let Ok(read_dir) = std::fs::read_dir(&directory) else {
            continue;
        };
        for item in read_dir.flatten() {
            entries += 1;
            if entries >= MAX_ENTRIES || apps.len() >= MAX_APPS {
                break;
            }
            let Ok(file_type) = item.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            let path = item.path();
            if file_type.is_dir() {
                stack.push((path, depth + 1));
                continue;
            }
            if !file_type.is_file() {
                continue;
            }
            let Some(name) = shortcut_name(&path) else {
                continue;
            };
            if should_skip(&name) {
                continue;
            }
            let group = group_label(root, &path);
            push_unique(
                apps,
                seen,
                name,
                path.to_string_lossy().into_owned(),
                group,
                Some(path),
            );
        }
    }
}

fn push_unique(
    apps: &mut Vec<AppEntry>,
    seen: &mut HashSet<String>,
    name: String,
    target: String,
    group: String,
    icon_source: Option<PathBuf>,
) {
    if apps.len() >= MAX_APPS {
        return;
    }
    let key = name.to_lowercase();
    if seen.insert(key.clone()) {
        apps.push(AppEntry {
            key,
            ..AppEntry::new(name, target, group, icon_source)
        });
    }
}

pub(crate) fn shortcut_name(path: &Path) -> Option<String> {
    let extension = path.extension()?.to_str()?;
    if !is_shortcut_extension(extension) {
        return None;
    }
    let name = path.file_stem()?.to_str()?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

pub(crate) fn is_shortcut_extension(extension: &str) -> bool {
    extension.eq_ignore_ascii_case("lnk")
        || extension.eq_ignore_ascii_case("url")
        || extension.eq_ignore_ascii_case("appref-ms")
}

pub(crate) fn should_skip(name: &str) -> bool {
    name.to_lowercase().starts_with("uninstall")
}

pub(crate) fn group_label(root: &Path, path: &Path) -> String {
    let Some(parent) = path.parent() else {
        return "Start Menu".to_string();
    };
    let Ok(relative) = parent.strip_prefix(root) else {
        return "Start Menu".to_string();
    };
    let parts: Vec<String> = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return "Start Menu".to_string();
    }
    let mut label = parts.join(" > ");
    if label.chars().count() > 64 {
        label = label.chars().take(64).collect::<String>() + "...";
    }
    label
}

pub fn load_icon(path: &Path) -> HICON {
    let path = crate::wide(&path.to_string_lossy());
    let mut info = SHFILEINFOW::default();
    let flags = SHGFI_ICON | SHGFI_LARGEICON;
    let result = unsafe {
        SHGetFileInfoW(
            path.as_ptr(),
            0,
            &mut info,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            flags,
        )
    };
    if result == 0 {
        std::ptr::null_mut()
    } else {
        info.hIcon
    }
}

pub fn destroy_icons(apps: &mut [AppEntry]) {
    for app in apps {
        if !app.icon.is_null() {
            unsafe {
                DestroyIcon(app.icon);
            }
            app.icon = std::ptr::null_mut();
        }
        app.icon_tried = false;
    }
}

pub fn ensure_icon(app: &mut AppEntry) {
    if app.icon_tried {
        return;
    }
    app.icon_tried = true;
    if let Some(source) = &app.icon_source {
        app.icon = load_icon(source);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_shortcut_extensions_case_insensitively() {
        assert!(is_shortcut_extension("lnk"));
        assert!(is_shortcut_extension("LNK"));
        assert!(is_shortcut_extension("url"));
        assert!(is_shortcut_extension("appref-ms"));
        assert!(!is_shortcut_extension("exe"));
        assert!(!is_shortcut_extension("txt"));
    }

    #[test]
    fn extracts_display_name_without_extension() {
        let name = shortcut_name(Path::new(r"C:\Start Menu\Visual Studio Code.lnk"));
        assert_eq!(name.as_deref(), Some("Visual Studio Code"));
        assert_eq!(shortcut_name(Path::new(r"C:\Start Menu\readme.txt")), None);
        assert_eq!(shortcut_name(Path::new(r"C:\Start Menu\.lnk")), None);
    }

    #[test]
    fn skips_uninstall_shortcuts_only() {
        assert!(should_skip("Uninstall Foo"));
        assert!(should_skip("UNINSTALL Foo"));
        assert!(!should_skip("foo UNINSTALL"));
        assert!(!should_skip("Install Foo"));
        assert!(!should_skip("Reinstall Foo"));
    }

    #[test]
    fn group_label_is_relative_and_falls_back() {
        let root = Path::new(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs");
        let nested = root
            .join("Accessories")
            .join("System Tools")
            .join("Foo.lnk");
        assert_eq!(group_label(root, &nested), "Accessories > System Tools");
        let flat = root.join("Bar.lnk");
        assert_eq!(group_label(root, &flat), "Start Menu");
    }

    #[test]
    fn long_group_label_truncates_with_ascii_dots() {
        let root = Path::new(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs");
        let nested = root.join("A".repeat(70)).join("Foo.lnk");
        let label = group_label(root, &nested);
        assert!(label.is_ascii());
        assert!(label.ends_with("..."));
        assert_eq!(label.chars().count(), 67);
    }

    #[test]
    fn app_key_is_lowercase() {
        let app = AppEntry::new(
            "Visual Studio Code".to_string(),
            "x".to_string(),
            "Start Menu".to_string(),
            None,
        );
        assert_eq!(app.key, "visual studio code");
    }
}
