<p align="center">
  <img src="docs/assets/app-icon.jpg" alt="Fint" width="180">
</p>

# Fint Launcher

**Alt+Space → type a few letters → Enter.** No mouse, no account, no waiting.

A small, keyboard-first Windows 11 launcher written in Rust with the Win32 API
only. No WebView, no GUI framework, no background indexer and no network calls.
It waits invisibly until you call it, reads only Start Menu shortcuts, and
writes nothing unless you explicitly ask.

A portable no-admin ZIP package lives in `installer/`, and a presentation site
lives in `docs/` (ready for GitHub Pages).

## Why it feels good to use

- **One gesture away** — Alt+Space (or Ctrl+Alt+Space) opens a 700×486 (logical
  px) frameless window in the Catppuccin Mocha palette. Esc clears the query,
  then hides it.
- **Search that keeps up** — results rank themselves as you type: exact name,
  prefix, word start, acronym, substring, then subsequence. Recently launched
  apps get a small, bounded boost.
- **Hands never leave the keyboard** — Enter, Ctrl+1–9, or a double-click
  launches through a single `ShellExecuteW` call.
- **Nothing to configure** — per-user and all-users Start Menu shortcuts are
  scanned on demand, plus built-in **Settings** and **Task Manager**. No setup
  wizard, no account.
- **Quiet by design** — one process, two hotkeys registered only while running,
  no keyboard hook, no polling, no telemetry.
- **You control sign-in** — nothing is created during build, test, or a normal
  launch; start-at-sign-in is a confirmed Ctrl+S opt-in.

## 60-second tour

1. Press **Alt+Space** (or **Ctrl+Alt+Space**) to bring up the window.
2. Type part of an app name — the list ranks itself live as you type.
3. Press **Enter**, **Ctrl+1–9**, or double-click a row to launch.

No mouse required. No setup wizard. No account.

### The keys

| Key | Action |
| --- | --- |
| Type | Filter the list |
| Up / Down / Tab / Shift+Tab | Move the selection |
| Enter | Launch the selected app |
| Ctrl+1 – Ctrl+9 | Launch that row directly |
| Esc | Clear the query, then hide |
| F5 / Ctrl+R | Rescan the Start Menu |
| F1 | Show font, hotkey and startup status |
| Ctrl+S | Enable/disable startup at sign-in (asks for confirmation) |
| Ctrl+Q | Quit |
| Alt+Space or Ctrl+Alt+Space | Show/hide the launcher |

Only one launcher process runs at a time. Starting a second copy shows the
existing window; a duplicate sign-in start exits quietly.

Both hotkey combinations are registered independently with `RegisterHotKey`
while the app runs; there is no keyboard hook and no persisted registration. A
conflict on one does not disable the other. The footer names whichever
combination is unavailable, the F1 dialog reports the exact registration
result, and every hotkey is unregistered on exit. If Windows refuses both, the
window stays visible so the launcher remains usable.

## Deep dive

Jump to: [startup](#startup-at-sign-in) · [font](#font) · [build](#build) ·
[dependencies](#dependencies) · [memory](#memory-measurement) ·
[privacy](#what-it-reads-and-writes) · [limits](#known-limitations) ·
[licence](#author-and-license) · [reference](#reference).

<a id="startup-at-sign-in"></a>
<details>
<summary><b>Startup at sign-in — your call, every time</b></summary>

Nothing is created during build, test or a normal launch. To enable it, open
the launcher and press **Ctrl+S**. A confirmation dialog asks before anything
is written. Answering "No" changes nothing.

If you confirm, exactly one file is created:

```
%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\Fint Launcher.lnk
```

It is a standard Windows shortcut whose target is this executable with the
argument `--hidden`, so it starts hidden and idle: no window is shown, no focus
is taken, and the Start Menu is not scanned until the hotkey opens the launcher.
Only the current user's Startup folder is used — no registry key, Task
Scheduler task, service, administrator privilege or all-users folder.

Enabling is idempotent: if the shortcut already belongs to this app, nothing is
written. If a different shortcut already uses that name, the app reports the
conflict and leaves it untouched. Disabling is also idempotent and removes only
that exact shortcut, after a second confirmation.

To turn it off:

- In the app: press **Ctrl+S** and confirm "Yes".
- In Windows: delete `Fint Launcher.lnk` from the Startup folder above (or
  remove it from Task Manager → Apps → Startup, where it appears as
  "Fint Launcher").

If the executable is moved or deleted the shortcut points to the old path and
will not start the app. The app still recognises its own shortcut by its
description, so Ctrl+S can remove it from the new location; otherwise delete
the old `.lnk` manually and re-enable after moving.

</details>

<a id="font"></a>
<details>
<summary><b>Font — VT323, loaded privately</b></summary>

The launcher uses the bundled **VT323** pixel font by Peter Hull and the VT323
Project Authors, downloaded from the official [Google Fonts
repository](https://github.com/googlefonts/vt323) under the SIL Open Font
License 1.1. The font file (`fonts/VT323.ttf`) and the full licence
(`fonts/OFL.txt`) stay inside this project. At startup the face is loaded
privately into this process with `AddFontMemResourceEx` and removed on exit;
nothing is installed system-wide. VT323 replaces the heavier Silkscreen face
with thinner strokes that remain readable at the launcher's small UI sizes.

Minecraftia was **not** used: the published versions are either "personal use
only" (a commercial licence is required for apps) or forbid redistribution of
the font file, so bundling it here is not permitted. VT323 is OFL-licensed,
which explicitly allows bundling and embedding with the licence included.

Every UI string is written with the ASCII characters the pixel font covers;
the old arrow, curly-quote and dash glyphs were replaced with readable ASCII
equivalents. The launcher verifies the required glyphs with
`GetGlyphIndicesW`; if the bundled font cannot be loaded it falls back to
Segoe UI. Press **F1** to see the font in use and the verification result.

</details>

## Build

Prerequisites: stable Rust with the MSVC target and the Visual Studio 2022 C++
build tools (linker + Windows 11 SDK).

```powershell
cargo build --release
```

The build writes `target\release\fint-launcher.exe` on your machine; `target/`
is generated output and is not in this repository. The binary is self-contained
apart from the Windows system DLLs. The committed `App_Icon.ico` is embedded
into the executable as icon resource 1 by `build.rs` (via the Windows SDK
`rc.exe`). It is used for the window / Alt+Tab icon and, through the shortcut's
existing `exe,0` icon location, for the Startup shortcut. To change the icon,
replace `App_Icon.ico` before building; `App_Icon.jpg` is not tracked here (the
site keeps a copy at `docs/assets/app-icon.jpg`). Run the built binary directly:

```powershell
.\target\release\fint-launcher.exe
```

`--hidden` starts with no window and no scan; it is what the optional Startup
shortcut uses. It is not needed for normal use.

Development checks:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
python docs/check.py
node --check docs/app.js
python installer/check.py
```

## Install from the repository

`installer/Fint-Launcher-Portable-v0.1.0.zip` is committed here. On a Windows 11
machine, extract it and double-click `fint-launcher.exe`; no admin rights or
account are needed. To copy the files into `%LOCALAPPDATA%\Fint Launcher` and
optionally add a Start Menu entry, run `Install.cmd` from inside the extracted
folder (not from the outer `installer/` folder), adding
`-CreateStartMenuShortcut` if you want that entry. The packaged
`SHA256SUMS.txt` is checked before any file is copied. The ZIP is unsigned, so
Windows may show SmartScreen; a checksum proves integrity, not who built it.
Press Ctrl+S in the launcher and confirm to start it at sign-in.

## Dependencies

Only [`windows-sys`](https://crates.io/crates/windows-sys) 0.61, which is a
thin, generated binding to the Win32 API (no runtime, no extra DLLs). UI is
drawn with GDI; the window uses DWM for rounded corners and dark mode.

<a id="memory-measurement"></a>
<details>
<summary><b>Memory measurement</b></summary>

The numbers below were measured on Windows 11 with Task Manager / PowerShell:

```powershell
$p = Get-Process fint-launcher
"Working set: {0:N2} MB" -f ($p.WorkingSet64 / 1MB)
"Private:     {0:N2} MB" -f ($p.PrivateMemorySize64 / 1MB)
```

Measured values for the release build:

| State | Working set | Private bytes | Handles |
| --- | --- | --- | --- |
| Visible, idle after the first paint | ~26 MB | ~5.5 MB | ~335 |
| Hidden (Esc) | ~26 MB | ~5.5 MB | ~335 |
| After browsing many rows | ~36 MB | ~7.7 MB | ~500 |

Icon handles are loaded lazily as rows are drawn and cached for the session, so
the numbers grow by up to ~10 MB once many distinct icons have been shown.
Nothing is released back to the OS until exit, and nothing grows while idle.

</details>

<a id="what-it-reads-and-writes"></a>
<details>
<summary><b>What it reads and writes — and safety boundaries</b></summary>

Reads only:

- `%APPDATA%\Microsoft\Windows\Start Menu\Programs` and
  `%ProgramData%\Microsoft\Windows\Start Menu\Programs` (shortcut files).
- `%SystemRoot%` to locate the Settings and Task Manager executables.
- The current clock (`GetLocalTime`) for the header.

Writes: **nothing by default**. The only file this program can ever write is
the single Startup-folder `.lnk` described above, and only after you confirm
Ctrl+S. There is no config file, no history file, no registry key, no service
and no scheduled task. Recent apps live in memory for the session only and are
capped at 16 entries.

Safety boundaries:

- Does not modify the registry, services, tasks, environment variables, file
  associations or firewall rules. The only startup item it can create or remove
  is its own shortcut in the current user's Startup folder, after confirmation.
- Does not index files or poll the disk. The Start Menu is scanned on demand
  (at most once per 120 s) and the scan is bounded to 1 000 apps, depth 8 and
  6 000 directory entries. A hidden start does not scan at all.
- Registers the global hotkeys only while running and unregisters both on exit.
- Launching is read-only OS integration: a single `ShellExecuteW` call.

</details>

<a id="known-limitations"></a>
<details>
<summary><b>Known limitations</b></summary>

- Store/UWP apps that have no Start Menu `.lnk` file are not listed (for
  example Calculator or Photos). Settings and Task Manager are built in.
- No file search, no window switching, no plugins, no themes, no settings UI.
- The list shows at most 50 results and 7 rows at a time.
- Either hotkey may be taken by another app; the footer and F1 dialog name the
  unavailable combination. If both are taken, a hidden start shows the window.

</details>

## Author and license

Fint Launcher is created and maintained by Abbas Ali. It is licensed under the
MIT License, Copyright (c) 2026 Abbas Ali. See `LICENSE`.

## Reference

The visual design follows `Mocha Style.xaml`, a MIT-licensed Flow Launcher
theme from SleepyCatHey's Ultimate Windows 11 Setup repository. The Flux
Launcher project was used only as a UX reference; no source or assets from it
are included. Licence and provenance notes are in `THIRD_PARTY_NOTICES.md`.
The source is published on GitHub. The portable ZIP is built locally from
`installer/` and is not code-signed.
