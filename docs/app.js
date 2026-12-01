/* Fint Launcher presentation site — dependency-free interaction layer.
   App names are generic examples in plain text, with no logos or assets.
   Behaviour notes come from the launcher source/README. The models here are
   illustrations, not the Windows app. */

const APPS = [
  { name: "Brave", group: "Browser" },
  { name: "Calculator", group: "Tools" },
  { name: "Chrome", group: "Browser" },
  { name: "Discord", group: "Chat" },
  { name: "File Explorer", group: "System" },
  { name: "Firefox", group: "Browser" },
  { name: "Notepad", group: "Tools" },
  { name: "Settings", group: "System" },
  { name: "Spotify", group: "Music" },
  { name: "Task Manager", group: "System" },
  { name: "Terminal", group: "Tools" }
];

const STAGES = [
  {
    kicker: "Search",
    heading: "Ranked search, no index.",
    body: "Exact names come first, then prefixes, word starts, acronyms, substrings and subsequences. Recent launches nudge the order.",
    points: ["50 results, 7 visible rows", "Start Menu shortcuts", "Settings and Task Manager built in"],
    art: { big: "br", chips: ["exact", "prefix", "acronym", "substring"] }
  },
  {
    kicker: "Keyboard",
    heading: "Every action has a key.",
    body: "Arrows move, Enter launches, Esc clears then hides, and Ctrl+1–9 launch a row. F5 rescans the Start Menu.",
    points: ["Alt+Space or Ctrl+Alt+Space opens it", "Both hotkeys register independently", "Conflicts are named in the footer"],
    art: { big: "↵", chips: ["Up / Down", "Enter", "Esc", "Ctrl+1-9"] }
  },
  {
    kicker: "Idle",
    heading: "Idle until you call it.",
    body: "The Start Menu is read on demand, at most once every 120 seconds. Nothing is written and recents stay in memory.",
    points: ["<10 MB private bytes while idle", "1,000 app and 6,000 entry scan caps", "No registry, services or tasks"],
    art: { big: "0", chips: ["no writes", "no index", "120s cache"] }
  },
  {
    kicker: "Startup",
    heading: "Startup is a choice.",
    body: "Ctrl+S asks first. Confirming creates one .lnk in your own Startup folder with --hidden. No answer means no file.",
    points: ["Idempotent enable and disable", "Foreign shortcuts are never touched", "Disable with Ctrl+S or delete the .lnk"],
    art: { big: ".lnk", chips: ["current user", "confirmed", "removable"] }
  }
];

const DEMO_DURATION = 14;
const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
if (!reduceMotion && "IntersectionObserver" in window) document.body.classList.add("js-reveal");

const byId = (id) => document.getElementById(id);
const shellOf = (name) => document.querySelector(`[data-launcher="${name}"]`);

/* One tiny reused buffer: a soft mechanical key tick, no audio file or worker. */
let keyAudio = null;
let keyBuffer = null;
let lastKeySound = 0;

function makeKeySoundBuffer(context) {
  const rate = context.sampleRate;
  const length = Math.floor(rate * 0.045);
  const buffer = context.createBuffer(1, length, rate);
  const data = buffer.getChannelData(0);
  let phase = 0;
  let noiseSeed = 1;
  for (let i = 0; i < length; i += 1) {
    const p = i / length;
    const freq = 720 - 260 * p;
    phase += (2 * Math.PI * freq) / rate;
    noiseSeed = (noiseSeed * 1664525 + 1013904223) >>> 0;
    const noise = (noiseSeed / 2147483648) - 1;
    const attack = Math.min(1, i / (rate * 0.0015));
    const body = Math.sin(phase) * 0.7 + Math.sin(phase * 2) * 0.12 + noise * 0.18 * (1 - p);
    data[i] = body * attack * Math.exp(-p * 8) * 0.32;
  }
  return buffer;
}

function playKeySound(inputType, data) {
  if (inputType === "insertFromPaste" || inputType === "insertFromDrop" || inputType === "insertCompositionText") return;
  const AudioContextClass = window.AudioContext || window.webkitAudioContext;
  if (!AudioContextClass) return;
  const now = performance.now();
  if (now - lastKeySound < 22) return;
  lastKeySound = now;
  try {
    if (!keyAudio) keyAudio = new AudioContextClass();
    if (keyAudio.state === "suspended") void keyAudio.resume();
    if (!keyBuffer) keyBuffer = makeKeySoundBuffer(keyAudio);
    const source = keyAudio.createBufferSource();
    source.buffer = keyBuffer;
    const seed = data && data.charCodeAt(0) ? data.charCodeAt(0) : 0;
    source.playbackRate.value = inputType && inputType.startsWith("delete")
      ? 0.86
      : 0.97 + (seed % 4) * 0.02;
    const gain = keyAudio.createGain();
    gain.gain.value = 0.85;
    source.connect(gain).connect(keyAudio.destination);
    source.onended = () => {
      source.disconnect();
      gain.disconnect();
    };
    source.start();
  } catch {
    /* Audio is decoration: the demo keeps working if playback is unavailable. */
  }
}

function escapeHtml(value) {
  return String(value).replace(/[&<>"']/g, (ch) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;"
  })[ch]);
}

function scoreName(name, query) {
  const n = name.toLowerCase();
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  if (n === q) return 100;
  if (n.startsWith(q)) return 90;
  if (n.split(/[^a-z0-9]+/).some((word) => word.startsWith(q))) return 80;
  const acronym = n.split(/[^a-z0-9]+/).filter(Boolean).map((word) => word[0]).join("");
  if (acronym.startsWith(q)) return 70;
  if (n.includes(q)) return 60;
  let at = 0;
  for (const ch of n) if (ch === q[at]) at += 1;
  return at === q.length ? 50 : -1;
}

function rankedApps(query) {
  return APPS
    .map((app, index) => ({ app, index, score: scoreName(app.name, query) }))
    .filter((item) => item.score >= 0)
    .sort((a, b) => b.score - a.score || a.app.name.localeCompare(b.app.name))
    .slice(0, 50);
}

function nowStamp() {
  const now = new Date();
  const time = `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`;
  const date = `${now.toLocaleDateString("en-GB", { weekday: "short" }).toUpperCase()} ${String(now.getDate()).padStart(2, "0")} ${now.toLocaleDateString("en-GB", { month: "short" }).toUpperCase()}`;
  return { time, date };
}

function rowsHtml(items, selected, mode) {
  if (!items.length) return '<p class="launcher-empty">No matches found</p>';
  return items.map((item, index) => {
    const active = index === selected;
    const option = mode === "playground" ? ` role="option" tabindex="-1" aria-selected="${active}" id="playground-row-${index}"` : "";
    const badge = `<span class="app-badge">${escapeHtml(item.app.name[0])}</span>`;
    const hotkey = index < 9 ? `<span class="row-hotkey">Ctrl ${index + 1}</span>` : "";
    return `<div class="launcher-row${active ? " is-selected" : ""}" data-index="${index}"${option}>${badge}<span class="app-copy"><span class="app-title">${escapeHtml(item.app.name)}</span><span class="app-sub">${escapeHtml(item.app.group)}</span></span>${hotkey}</div>`;
  }).join("");
}

function launcherHtml(mode, query, selected) {
  const stamp = nowStamp();
  const listId = `${mode}-list`;
  const input = mode === "playground"
    ? `<input class="search-input" id="launcher-input" type="text" maxlength="64" autocomplete="off" spellcheck="false" placeholder="Search apps" aria-label="Search apps" aria-controls="${listId}">`
    : `<div class="search-input">${escapeHtml(query || "Search apps")}</div>`;
  const listRole = mode === "playground" ? ' role="listbox" aria-label="Applications"' : "";
  return `
    <div class="launcher-top">
      <svg class="search-icon" viewBox="0 0 24 24" fill="none" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6.5" stroke="currentColor" stroke-width="2"/><path d="M15.5 15.5 21 21" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>
      ${input}
      <div class="search-underline"></div>
      <div class="clock">${stamp.time}</div>
      <div class="date">${stamp.date}</div>
    </div>
    <div class="launcher-sep"></div>
    <div class="launcher-list" id="${listId}"${listRole}>${rowsHtml(rankedApps(query), selected, mode)}</div>
    <div class="launcher-footer">
      <div class="launcher-hint"><strong>UP/DN move</strong>&nbsp; ENTER launch&nbsp; ESC hide&nbsp; F1 status</div>
      <div class="launcher-hint">Alt+Space / Ctrl+Alt+Space open</div>
      <div class="count">${selected + 1} of ${rankedApps(query).length}</div>
    </div>`;
}

function buildLaunchers() {
  ["hero", "playground", "demo"].forEach((mode) => {
    const shell = shellOf(mode);
    if (shell) shell.innerHTML = launcherHtml(mode, "", 0);
  });
}

function fitWindows() {
  document.querySelectorAll(".window-wrap").forEach((wrap) => {
    const shell = wrap.querySelector(".window-shell");
    if (!shell) return;
    const available = wrap.parentElement.clientWidth;
    // Fit the container exactly; never overflow it and never upscale beyond 1.
    const scale = Math.min(1, available / 700);
    shell.style.transform = `scale(${scale})`;
    wrap.style.width = `${700 * scale}px`;
    wrap.style.height = `${486 * scale}px`;
  });
}

/* Feature stages */
let currentStage = 0;

function moveStageMarker(index) {
  const tabs = Array.from(document.querySelectorAll(".stage-tab"));
  const marker = byId("stage-marker");
  const tab = tabs[index];
  if (!tab || !marker) return;
  marker.style.width = `${tab.offsetWidth}px`;
  marker.style.height = `${tab.offsetHeight}px`;
  marker.style.transform = `translate(${tab.offsetLeft}px, ${tab.offsetTop}px)`;
}

function renderStage(index) {
  currentStage = index;
  const stage = STAGES[index];
  if (!stage) return;
  byId("stage-kicker").textContent = stage.kicker;
  byId("stage-heading").textContent = stage.heading;
  byId("stage-body").textContent = stage.body;
  byId("stage-points").innerHTML = stage.points.map((point) => `<li>${escapeHtml(point)}</li>`).join("");
  byId("stage-art").innerHTML = `<div class="stage-visual"><strong>${escapeHtml(stage.art.big)}</strong><div class="visual-chips">${stage.art.chips.map((chip) => `<span>${escapeHtml(chip)}</span>`).join("")}</div></div>`;

  document.querySelectorAll(".stage-tab").forEach((tab, tabIndex) => {
    const active = tabIndex === index;
    tab.classList.toggle("is-active", active);
    tab.setAttribute("aria-selected", String(active));
    tab.tabIndex = active ? 0 : -1;
  });
  byId("stage-panel").setAttribute("aria-labelledby", `stage-tab-${index}`);
  moveStageMarker(index);
}

function setupStages() {
  const tabs = Array.from(document.querySelectorAll(".stage-tab"));
  tabs.forEach((tab, index) => {
    tab.addEventListener("click", () => renderStage(index));
    tab.addEventListener("keydown", (event) => {
      const next = { ArrowRight: index + 1, ArrowLeft: index - 1, Home: 0, End: tabs.length - 1 }[event.key];
      if (next === undefined) return;
      event.preventDefault();
      const target = (next + tabs.length) % tabs.length;
      tabs[target].focus();
      renderStage(target);
    });
  });
  renderStage(0);
}

function setupSpotlight() {
  if (reduceMotion || !window.matchMedia("(pointer: fine)").matches) return;
  document.querySelectorAll(".spotlight-surface").forEach((surface) => {
    surface.addEventListener("pointermove", (event) => {
      const rect = surface.getBoundingClientRect();
      surface.style.setProperty("--mx", `${event.clientX - rect.left}px`);
      surface.style.setProperty("--my", `${event.clientY - rect.top}px`);
      surface.classList.add("is-lit");
    });
    surface.addEventListener("pointerleave", () => surface.classList.remove("is-lit"));
  });
}

/* Interactive launcher model */
const playground = { query: "", selected: 0, hidden: false };

function playgroundItems() {
  return rankedApps(playground.query);
}

function updatePlayground(message) {
  const shell = byId("playground-window");
  const list = byId("playground-list");
  const input = byId("launcher-input");
  const items = playgroundItems();
  playground.selected = Math.max(0, Math.min(playground.selected, items.length - 1));
  list.innerHTML = rowsHtml(items, playground.selected, "playground");
  shell.querySelector(".count").textContent = `${items.length ? playground.selected + 1 : 0} of ${items.length}`;
  if (!items.length) {
    shell.querySelector(".launcher-empty").textContent = `No matches for "${playground.query}"`;
  }
  if (input) {
    input.setAttribute("aria-activedescendant", items.length ? `playground-row-${playground.selected}` : "");
  }
  if (message) byId("launcher-status").textContent = message;
}

function movePlayground(delta) {
  const items = playgroundItems();
  if (!items.length) return;
  playground.selected = (playground.selected + delta + items.length) % items.length;
  updatePlayground();
}

function launchPlayground(index) {
  const items = playgroundItems();
  const item = items[index ?? playground.selected];
  if (!item) return;
  updatePlayground(`Demo only: "${item.app.name}" would be launched here.`);
}

function setPlaygroundHidden(hidden) {
  playground.hidden = hidden;
  byId("playground-window").classList.toggle("is-hidden", hidden);
  byId("hotkey-alt").classList.toggle("is-on", !hidden);
  byId("hotkey-ctrl").classList.toggle("is-on", !hidden);
  byId("launcher-status").textContent = hidden
    ? "Window hidden. Use a hotkey chip to bring it back."
    : "Window shown. Type to filter the list.";
}

function setupPlayground() {
  const shell = byId("playground-window");
  const input = byId("launcher-input");
  const list = byId("playground-list");

  input.addEventListener("input", (event) => {
    playKeySound(event.inputType, event.data);
    playground.query = input.value;
    playground.selected = 0;
    updatePlayground();
  });

  input.addEventListener("keydown", (event) => {
    const key = event.key;
    if (key === "ArrowDown") { event.preventDefault(); movePlayground(1); return; }
    if (key === "ArrowUp") { event.preventDefault(); movePlayground(-1); return; }
    if (key === "Enter") { event.preventDefault(); launchPlayground(); return; }
    if (key === "Escape") {
      event.preventDefault();
      if (playground.query) {
        input.value = "";
        playground.query = "";
        playground.selected = 0;
        updatePlayground("Query cleared.");
      } else {
        setPlaygroundHidden(true);
      }
      return;
    }
    if (key === "F1") {
      event.preventDefault();
      byId("launcher-status").textContent = "Status: VT323 pixel font verified; both hotkeys available; startup is opt-in via Ctrl+S.";
      return;
    }
    if (key === "F5") {
      event.preventDefault();
      byId("launcher-status").textContent = "Demo rescan complete. The list is unchanged.";
      return;
    }
    if (event.ctrlKey && /^[1-9]$/.test(key)) {
      event.preventDefault();
      launchPlayground(Number(key) - 1);
    }
  });

  list.addEventListener("click", (event) => {
    const row = event.target.closest(".launcher-row");
    if (!row) return;
    playground.selected = Number(row.dataset.index);
    updatePlayground();
    input.focus();
  });

  list.addEventListener("dblclick", (event) => {
    const row = event.target.closest(".launcher-row");
    if (!row) return;
    launchPlayground(Number(row.dataset.index));
  });

  byId("hotkey-alt").addEventListener("click", () => setPlaygroundHidden(!playground.hidden));
  byId("hotkey-ctrl").addEventListener("click", () => setPlaygroundHidden(!playground.hidden));
  byId("launcher-clear").addEventListener("click", () => {
    input.value = "";
    playground.query = "";
    playground.selected = 0;
    updatePlayground("Query cleared.");
    input.focus();
  });
  byId("launcher-refresh").addEventListener("click", () => {
    byId("launcher-status").textContent = "Demo rescan complete. The list is unchanged.";
    input.focus();
  });

  updatePlayground();
  setPlaygroundHidden(false);
  byId("launcher-status").textContent = "Ready. Type to filter, or use the hotkey chips to hide and show.";
}

/* Code-driven demo: silent, viewport-triggered, no visible controls. */
let demoTime = reduceMotion ? 4.5 : 0;
let demoPlaying = false;
let demoFrame = 0;
let demoLast = 0;
let demoSignature = "";
let demoStatic = reduceMotion;

function demoInView() {
  const rect = byId("demo").getBoundingClientRect();
  return rect.top < window.innerHeight * 0.75 && rect.bottom > window.innerHeight * 0.25;
}

function demoState(t) {
  if (t < 0.8) return { hidden: true, query: "", selected: 0, caption: "Everything starts from the keyboard." };
  if (t < 2.2) return { hidden: false, query: "", selected: 0, caption: "Alt+Space wakes it up." };
  if (t < 2.9) return { hidden: false, query: "b", selected: 0, caption: "Typing filters the list immediately." };
  if (t < 3.8) return { hidden: false, query: "br", selected: 0, caption: "Exact names and prefixes surface first." };
  if (t < 5.4) return { hidden: false, query: "brave", selected: 0, caption: "One clear result." };
  if (t < 6.8) return { hidden: false, query: "brave", selected: 0, caption: "Enter launches only what you choose." };
  if (t < 8.2) return { hidden: false, query: "brave", selected: 0, caption: "No auto-launch. No hidden work." };
  if (t < 9.6) return { hidden: true, query: "", selected: 0, caption: "The window gets out of the way." };
  if (t < 11) return { hidden: false, query: "", selected: 0, dialog: true, caption: "Startup is opt-in, with a confirmation." };
  if (t < 12.4) return { hidden: false, query: "", selected: 0, shortcut: true, caption: "One shortcut. Current user only." };
  if (t < 13.2) return { hidden: false, query: "", selected: 0, shortcut: true, caption: "F1 reports the font, hotkeys and startup state." };
  return { hidden: true, query: "", selected: 0, caption: "Everything starts from the keyboard." };
}

function renderDemo() {
  const state = demoState(demoTime);
  const signature = `${state.hidden}|${state.query}|${state.selected}`;
  if (signature !== demoSignature) {
    const shell = byId("demo-window");
    shell.innerHTML = launcherHtml("demo", state.query, state.selected);
    shell.classList.toggle("is-hidden", state.hidden);
    demoSignature = signature;
  }
  byId("demo-dialog").hidden = !state.dialog;
  byId("demo-shortcut").hidden = !state.shortcut;
  byId("demo-caption").textContent = demoStatic
    ? "Reduced motion: showing a still frame."
    : state.caption;
}

function demoTick(stamp) {
  if (!demoPlaying) return;
  if (!demoLast) demoLast = stamp;
  demoTime += (stamp - demoLast) / 1000;
  demoLast = stamp;
  if (demoTime >= DEMO_DURATION) demoTime -= DEMO_DURATION;
  renderDemo();
  demoFrame = requestAnimationFrame(demoTick);
}

function setDemoPlaying(playing) {
  demoPlaying = playing;
  demoLast = 0;
  cancelAnimationFrame(demoFrame);
  if (playing) demoFrame = requestAnimationFrame(demoTick);
}

function setupDemo() {
  renderDemo();

  if (reduceMotion || !("IntersectionObserver" in window)) {
    demoTime = 4.5;
    demoStatic = true;
    renderDemo();
    return;
  }

  const observer = new IntersectionObserver((entries) => {
    const visible = entries.some((entry) => entry.isIntersecting && entry.intersectionRatio >= 0.35);
    if (visible && !demoPlaying && !document.hidden) setDemoPlaying(true);
    if (!visible && demoPlaying) setDemoPlaying(false);
  }, { threshold: [0, 0.35] });
  observer.observe(byId("demo"));
  document.addEventListener("visibilitychange", () => {
    if (document.hidden && demoPlaying) setDemoPlaying(false);
    else if (!document.hidden && !demoPlaying && demoInView()) setDemoPlaying(true);
  });
}

/* Scroll reveals and navigation state */
function setupObservers() {
  const reveals = Array.from(document.querySelectorAll(".reveal"));
  if ("IntersectionObserver" in window && !reduceMotion) {
    const revealObserver = new IntersectionObserver((entries) => {
      entries.forEach((entry) => {
        if (entry.isIntersecting) {
          entry.target.classList.add("in-view");
          revealObserver.unobserve(entry.target);
        }
      });
    }, { threshold: 0.14 });
    reveals.forEach((element) => revealObserver.observe(element));

    const links = Array.from(document.querySelectorAll(".nav-link"));
    const sectionObserver = new IntersectionObserver((entries) => {
      entries.forEach((entry) => {
        if (!entry.isIntersecting) return;
        links.forEach((link) => link.classList.toggle("is-current", link.getAttribute("href") === `#${entry.target.id}`));
      });
    }, { rootMargin: "-40% 0px -55% 0px" });
    ["overview", "explore", "demo", "specs"].forEach((id) => {
      const section = byId(id);
      if (section) sectionObserver.observe(section);
    });
  } else {
    reveals.forEach((element) => element.classList.add("in-view"));
  }
}

buildLaunchers();
setupStages();
setupSpotlight();
setupPlayground();
setupDemo();
setupObservers();
fitWindows();
window.addEventListener("resize", () => {
  fitWindows();
  moveStageMarker(currentStage);
});
