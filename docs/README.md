# Fint Launcher - presentation site

A standalone, dependency-free website that presents Fint Launcher, created and
maintained by Abbas Ali. It lives in `docs/` and does not modify the launcher
source, config, assets or binary. GitHub Pages can serve this folder directly.

## Run

From the `docs` folder:

```powershell
python -m http.server 8080
```

Then open `http://localhost:8080`. Opening `index.html` directly also works.

## Checks

```powershell
python check.py
node --check app.js
```

`check.py` validates anchors, local assets, button types, CSS brace balance and
JS syntax. No bundler, package manager or framework is required.

## What is here

- `index.html` — semantic page: hero, four feature stages, interactive launcher
  model, code-driven demo, verified specs and footer.
- `styles.css` — Catppuccin Mocha palette, responsive layout, layered gradients,
  reveal transitions and reduced-motion handling.
- `app.js` — stage tabs, launcher model, demo timeline and scroll reveals.
- `assets/SpaceGrotesk.ttf` and `assets/SpaceGrotesk-OFL.txt` — OFL 1.1 text
  family used for headings, body, navigation and controls.
- `assets/VT323.ttf` and `assets/VT323-OFL.txt` — copies of the launcher’s
  bundled font and its SIL OFL 1.1 licence, used for the launcher model.
- `assets/app-icon.jpg` — a copy of the project’s app icon, used for branding.
- `check.py` — the sanity check above.

## Typography

Two type roles only: Space Grotesk for reading text (headings, body, navigation
and controls) and the bundled VT323 for the launcher replica and short system
labels. Segoe UI / system-ui remain as local fallbacks. Tokens in `styles.css`
cover the scale, leading and tracking, so headings, body copy and labels stay
consistent across breakpoints. Both web fonts are preloaded with
`font-display: swap`, and each licence ships beside its font.

The hero uses a tighter uppercase display heading, a thin rule above the stats,
and tabular numerals for data — a restrained nod to the reference's editorial
composition without adopting its typefaces, colours or layout.

Copy was tightened to specific launcher behaviour: the hero says what to
press, stage text names the real ranking and key actions, and the details
section is a short ledger rather than a card grid. No performance or feature
claims were added.

## Interaction model

- **Stages** are a tablist with a gliding active marker, adapted from React Bits
  **Stepper**; arrow keys, Home and End switch stages.
- **Launcher model** accepts typing, Up/Down, Enter, Escape, F1, F5 and
  Ctrl+1–9. Row clicks select; double-click shows the would-launch status. The
  Alt+Space and Ctrl+Alt+Space chips hide/show the modelled window. The panel
  uses a subtle React Bits **Spotlight Card** pointer highlight.
- **Demo** is a self-contained, silent animation with no visible controls. It
  autoplays when in view, pauses when offscreen or the tab is hidden, and loops
  from a hidden frame back to the same hidden frame. It is explicitly labelled
  as code-driven, not a recording or the real executable.

## Motion and assumptions

Motion follows the timing ideas of motion.dev. Three React Bits patterns are
adapted in plain CSS/JS: **Stepper** for the stage tabs, **Spotlight Card** for
the interactive panels, and **Fade Content** for scroll reveals; the active nav
pill follows the **Pill Nav** idea. No React, GSAP or three.js is imported: the
subject is a flat 2D window, so those would add weight without value.

Every feature claim comes from the launcher `README.md` or source: the palette,
VT323 font, 700×486 window, 50 results / 7 rows, 120-second scan cache,
single-instance guard, opt-in Startup shortcut and hotkey behaviour. The
`<10 MB` figure is the idle private-byte measurement from the launcher README;
working set is higher (~26 MB). No file search, window switching, plugins,
themes or settings UI are claimed.

## App-name examples

The preview lists generic, widely known apps rather than anything from the
build machine: Brave, Calculator, Chrome, Discord, File Explorer, Firefox,
Notepad, Settings, Spotify, Task Manager and Terminal. Each name is plain text
with a one-letter badge. No brand logos, icons, screenshots, copy or other
assets are bundled, and nothing implies sponsorship or endorsement.

Brand rules were checked before choosing these names: [Google allows plain-text
references](https://partnermarketinghub.withgoogle.com/brands/google/branding-guidelines/how-to-talk-about-googles-brand),
[Mozilla allows truthful text references to unmodified products](https://www.mozilla.org/en-US/foundation/trademarks/policy),
[Discord's guidelines permit factual name use while restricting logos and
look-and-feel](https://discord.com/branding), and [Brave](https://brave.com/brave-branding-assets/)
and [Spotify](https://developer.spotify.com/documentation/design) publish asset
rules that are not triggered here because no marks or content are used. Plain
descriptive naming is nominative reference, not trademark licensing; no
permission from those companies is claimed.

`prefers-reduced-motion` removes decorative animation, reveals content
immediately, and shows a still demo frame with an explicit note instead of
autoplaying. Keyboard focus is visible throughout.
