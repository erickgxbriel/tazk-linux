<div align="center">

# Tazk (Linux)

**A minimalist, offline-first task, notes, calendar, focus, and habit tracker.**  
Built in **Rust + GPUI** with frosted glass, GPU backdrop blur/saturation, compositor window blur (Wayland/X11), spring-physics motion, and offline **JSON v7 backup / Syncthing** compatibility with [**Tazk for Android**](https://github.com/erickgxbriel/tazk).

![Rust](https://img.shields.io/badge/Rust-2021-000000?style=flat-square&logo=rust&logoColor=F5F5F7)
![UI](https://img.shields.io/badge/UI-GPUI-000000?style=flat-square)
![Offline First](https://img.shields.io/badge/Offline--First-Local%20SQLite-000000?style=flat-square)
![License: GPLv3](https://img.shields.io/badge/License-GPLv3-000000?style=flat-square)

</div>

---

## Features

- **Dark Frosted Glass Design:** Translucent surfaces with real `backdrop_blur`, `backdrop_saturate`, and `backdrop_tint`, configurable window opacity (95% default), corner rounding presets (*Square, Subtle, Rounded, Round*), and native Wayland/X11 compositor blur with automatic opaque fallback when disabled.
- **Tasks (`Ctrl+1`):** Inbox, Today, Completed, and Smart Lists; priorities, alarm toggle, subtasks checklist (inline on home cards), due dates/times, recurring rules (*Daily, Weekdays, Weekly, Monthly*), manual reordering, postpone overdue, context menu (right-click or `⋯`), and quick Focus linking.
- **Calendar (`Ctrl+2`):** Weekly strip and navigable monthly grid with daily tasks, time blocking, and scheduled habits.
- **Focus (`Ctrl+3`):** GPU canvas-rendered Pomodoro & Stopwatch orb (`15/3`, `25/5`, `50/10`), clickable linked task picker, completion screen, auto-start toggles, and native Linux desktop notifications.
- **Habits (`Ctrl+4`):** Daily, specific days, or X-per-week habits grouped by time of day, daily quantity targets, finite goal duration, reminder time, streak calculation, context menu (right-click or `⋯`), and overview modal.
- **Notes (`Ctrl+5`):** Distraction-free Markdown editor with live block rendering, mixed inline spans (`**bold**`, `*italic*`, `<u>underline</u>`, `~~strike~~`, `==highlight==`, `` `code` ``), clickable checklists, Lucide formatting dock with active states, trash/restore, context menu (right-click or `⋯`), `.md` export, and note-to-task conversion.
- **Global Search (`Ctrl+K`) & Stats:** Search across tasks, notes, subtasks, habits, and focus sessions.
- **Keyboard Shortcuts (`Ctrl+/`):** Contextual `Ctrl+N` (new task/habit/note), `Ctrl+1–5` (switch tabs), `Ctrl+K` (search), `Ctrl+,` (settings), `Ctrl+S` (save active editor), and `Escape` (close menu/modal).
- **Multilingual & Portable:** Instant switching between **Português (BR)**, **English**, and **Español**, with **JSON v7 Backup/Restore** and **Syncthing (offline LWW + tombstones)** compatible with [Tazk Android](https://github.com/erickgxbriel/tazk).

---

## Testing

The test suite includes unit, integration, property-based (`proptest`), and JSON contract snapshot (`insta`) tests:

```bash
cargo test -j 2
```

---

## Build & Local Install

### Build
```bash
cargo test
cargo build --release
```

### Install locally for your user
```bash
install -Dm755 target/release/tazk ~/.local/bin/tazk
install -Dm644 assets/tazk.desktop ~/.local/share/applications/tazk.desktop
install -Dm644 assets/tazk-icon-64.png ~/.local/share/icons/hicolor/64x64/apps/tazk.png
install -Dm644 assets/tazk-icon-128.png ~/.local/share/icons/hicolor/128x128/apps/tazk.png
install -Dm644 assets/tazk.png ~/.local/share/icons/hicolor/256x256/apps/tazk.png
```

---

## Credits

- Visual design direction inspired by [Sonora](https://github.com/sonorahq/sonora).
- Built on the [`sonorahq/gpui`](https://github.com/sonorahq/gpui) fork of [GPUI](https://github.com/zed-industries/zed).
- Icons from [Lucide](https://lucide.dev/).
