# Application logging

This document describes how Webcam Tracker records application logs, where they are stored, and how to read them.

---

## Overview

- **Single log destination:** Both the Rust backend and the frontend (JavaScript/React) write to the **same log file** via **tauri-plugin-log**.
- **Backend:** Uses the Rust `log` crate (`info!`, `warn!`, `error!` macros).
- **Frontend:** Uses a custom `logger` in `src/lib/logger.ts` that calls `@tauri-apps/plugin-log`; all frontend messages are prefixed with `[frontend]` so they can be distinguished from backend logs.

---

## Where logs are stored

| Platform | Log directory |
|----------|----------------|
| macOS | `~/Library/Logs/com.webcamtracker.app/` |

The plugin manages log files in that directory (e.g. rotation, file names). Paths are determined by tauri-plugin-log; the app does not set a custom log file name.

**Example:** List log files:
```bash
ls -la ~/Library/Logs/com.webcamtracker.app/
```

**Example:** Tail the latest log output:
```bash
cat ~/Library/Logs/com.webcamtracker.app/*.log | tail -200
```

---

## Backend (Rust) logging

### How it works

- **Crate:** Rust code uses the `log` crate.
- **Macros:** `info!`, `warn!`, `error!` (from `use log::{info, warn};` etc.).
- **Plugin config:** In `src-tauri/src/lib.rs`, tauri-plugin-log is registered with `.level(LevelFilter::Info)`, so **info, warn, and error** are written; trace and debug are not.
- **Target:** Each log line has a **target** (e.g. module path like `webcam_tracker_lib::camera::monitor`). The exact format depends on the plugin/fern configuration; the target helps identify which Rust module produced the line.

### Where backend logging is used

| Module | Typical use |
|--------|-------------|
| `lib.rs` | App lifecycle, camera monitoring start/stop, session end on close |
| `commands.rs` | Command entry/exit, **error!** on command failures (lock, DB, I/O) |
| `camera/monitor.rs` | Subsystem detection, log stream spawn/stop |
| `session/manager.rs` | Session start/end, tracking pause/resume, orphan recovery |
| `storage/db.rs` | DB init, insert/update session |

### What backend logs look like

- `Camera monitor: detected subsystem=controlcenter`
- `Session started: app=FaceTime id=42`
- `get_sessions: failed to lock session manager: ...`
- `Storage: inserted session app=zoom.us id=43`

Backend lines do **not** contain the `[frontend]` prefix.

---

## Frontend (JavaScript/React) logging

### How it works

- **Module:** `src/lib/logger.ts` exports a `logger` with `info()`, `warn()`, and `error()`.
- **Implementation:** Each call builds a message (optionally appending an `Error` message and stack), prefixes it with **`[frontend]`**, then sends it to `@tauri-apps/plugin-log` (same file as Rust). If the plugin is unavailable (e.g. browser dev), it falls back to `console.info` / `console.warn` / `console.error` with the same prefixed message.
- **Levels:** Only what the app explicitly sends: there is no automatic capture of `console.*` or uncaught errors (see “What is not logged” below).

### Where frontend logging is used

The `logger` is used in **catch blocks and error paths** when:

- Checking or granting consent (`App.tsx`, `PermissionGate.tsx`)
- Checking log access (`PermissionGate.tsx`)
- Fetching sessions or tracking status (`useSessions.ts`, `useTracking.ts`)
- Pausing/resuming tracking (`TrackingControls.tsx`, `useTracking.ts`)
- Loading dashboard data or resuming tracking (`Dashboard.tsx`)
- Exporting CSV (`ExportButton.tsx`)
- Opening camera settings (`SessionRow.tsx`)

So any **caught** error that is passed to `logger.error("...", error)` appears in the application log with the `[frontend]` prefix.

### What frontend logs look like

- `[frontend] Error fetching sessions: ...`
- `[frontend] Error checking consent: ...`
- `[frontend] Error toggling tracking: ...`

Every frontend line in the app log file **starts with `[frontend]`**.

---

## Distinguishing frontend vs backend in the log file

| Source | How to identify |
|--------|------------------|
| **Frontend** | Line contains the literal `[frontend]` (e.g. at the start of the message). |
| **Backend** | Line does **not** contain `[frontend]`; may contain Rust-style module paths or backend message patterns. |

**Example – show only frontend lines:**
```bash
grep "\[frontend\]" ~/Library/Logs/com.webcamtracker.app/*.log
```

**Example – show only backend lines (exclude frontend):**
```bash
grep -v "\[frontend\]" ~/Library/Logs/com.webcamtracker.app/*.log
```

---

## Uncaught exceptions and unhandled promise rejections

Global handlers are registered in `src/lib/globalErrorHandlers.ts` and installed from `main.tsx` at startup:

- **`window.onerror`** – Logs uncaught synchronous exceptions with message, source, line/column, and stack (when available). Logged as `[frontend] Uncaught exception ...`.
- **`window.onunhandledrejection`** – Logs unhandled promise rejections with the rejection reason (message and stack if it’s an `Error`). Logged as `[frontend] Unhandled promise rejection ...`.

Both use the same `logger` and appear in the application log file with the `[frontend]` prefix.

## What is not logged

- **Raw `console.log` / `console.error` / etc.** – Only the devtools (or WebView) console; not written to the application log file unless the code uses `logger` instead.
- **Trace and debug** – Rust `trace!` and `debug!` are filtered out by the current `LevelFilter::Info`; only info, warn, and error are persisted.

---

## Log level configuration

- **Backend:** In `src-tauri/src/lib.rs`, the plugin is built with:
  ```rust
  tauri_plugin_log::Builder::new()
      .level(tauri_plugin_log::log::LevelFilter::Info)
      .build()
  ```
  So the minimum level written to the log file is **Info**. Changing this (e.g. to `Debug`) would require a code change and a new build.

---

## IPC and command failures

When a Tauri command fails (e.g. `invoke("get_sessions")` returns an error or the IPC layer fails):

- **Frontend:** The promise rejects. If the caller uses `try/catch` and `logger.error(...)`, you get a **`[frontend]`** line (e.g. `[frontend] Error fetching sessions: ...`).
- **Backend:** If the command ran and returned `Err(...)`, `commands.rs` also logs with `error!(...)`, so you see a backend line (e.g. `get_sessions: failed to lock session manager`).

So: a **frontend** error line for an invoke indicates a command or IPC failure; a matching **backend** error line for that command means the failure was inside the command (e.g. lock/DB), not a transport-level IPC break.

---

## Summary

| Aspect | Detail |
|--------|--------|
| **Where** | `~/Library/Logs/com.webcamtracker.app/` (macOS) |
| **Backend** | Rust `log` crate → tauri-plugin-log; no `[frontend]` prefix |
| **Frontend** | `src/lib/logger.ts` → plugin; every message prefixed with `[frontend]` |
| **Levels** | Info, warn, error (trace/debug not written) |
| **Filter frontend** | `grep "\[frontend\]" .../com.webcamtracker.app/*.log` |
