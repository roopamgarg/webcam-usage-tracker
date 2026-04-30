# Webcam Tracker — Customer Success Debugging Guide

Use this guide when on a call with a customer whose app is **not capturing webcam events**. Work through the steps in order; most issues are resolved by Step 2 or 3.

**See also:** [How we log (LOGGING.md)](LOGGING.md) — where logs are stored, frontend vs backend, and how to read them.

---

## Quick reference

| Item | Value |
|------|--------|
| App name | Webcam Tracker |
| Bundle ID | `com.webcamtracker.app` |
| Log folder | `~/Library/Logs/com.webcamtracker.app/` |
| Database | `~/Library/Application Support/com.webcamtracker.app/sessions.db` |
| Consent file | `~/.webcam-tracker-consent` |

---

## Minimum system requirements

| Requirement | Minimum |
|-------------|---------|
| **Operating system** | macOS 12 (Monterey) or later |
| **Platform** | macOS only (Windows/Linux not supported) |
| **Architecture** | Apple Silicon (M1, M2, M3, or later) **or** Intel (x86_64). The app build must match the customer’s Mac (e.g. Apple Silicon build on M1/M2/M3, Intel build on Intel Macs). |
| **Storage** | 100 MB free disk space (app install + session database and logs). Log and database size grows with use; recommend a few hundred MB free for long-term use. |
| **Permissions** | Full Disk Access (required for reading system logs) |
| **Hardware** | Mac with built-in or connected camera (for events to be generated) |

If the customer is on an older macOS, a different OS, or an unsupported architecture, the app will not work as intended. Use **Step 0** to confirm their macOS version before continuing. To check architecture, have them run: `uname -m` — `arm64` = Apple Silicon, `x86_64` = Intel.

---

## Step 0: Gather system info

Have the customer run:

```bash
sw_vers
```

Note the **macOS version**. The app uses different system log subsystems by version:

- **macOS 14+ (Sonoma)** → `com.apple.controlcenter`
- **Some Ventura** → `com.apple.SkyLight`
- **Monterey and earlier** → `com.apple.cameracapture`
- **Fallback** → `com.apple.cmio`

---

## Step 1: Confirm Full Disk Access (most common fix)

The app **must** have Full Disk Access to read system logs. Without it, no webcam events are captured.

### 1a. Visual check (most reliable)

Ask the customer to:

1. Open **System Settings**
2. Go to **Privacy & Security → Full Disk Access**
3. Find **Webcam Tracker** in the list
4. Ensure the toggle is **ON**
5. If it’s not in the list, click **+** and add the app from **Applications**

**Important:** After turning Full Disk Access ON, the customer must **quit and reopen** the app.

### 1b. Check if the *app* has FDA (not just Terminal)

Running `log show` in Terminal tests **Terminal’s** access, not the app’s. To check the app specifically, either:

- Rely on the visual check above, or  
- Have the customer run (may need their password):

```bash
sudo sqlite3 /Library/Application\ Support/com.apple.TCC/TCC.db \
  "SELECT client, auth_value FROM access WHERE service = 'kTCCServiceSystemPolicyAllFiles';"
```

Look for `com.webcamtracker.app`. `auth_value = 2` means granted; `0` means denied; missing row means never added.

---

## Step 2: Check consent file

The app only tracks after the user has completed the welcome flow and granted consent.

Have the customer run:

```bash
ls -la ~/.webcam-tracker-consent
```

- **File exists** → Consent was granted; continue to Step 3.
- **No such file** → They never clicked “Get Started.” Ask them to open the app and complete the onboarding (consent + Full Disk Access if prompted).

---

## Step 3: Read the app’s log file

Logs show whether the monitor started and which subsystem was used. For how app logging works (where files live, frontend vs backend), see [LOGGING.md](LOGGING.md).

Have the customer run:

```bash
ls -la ~/Library/Logs/com.webcamtracker.app/
```

Then:

```bash
cat ~/Library/Logs/com.webcamtracker.app/*.log | tail -150
```

**Look for:**

| Log message | Meaning |
|-------------|--------|
| `Camera monitor: detected subsystem=...` | Subsystem chosen (controlcenter, skylight, cameracapture, cmio) |
| `Camera monitor: log stream process spawned` | Log streaming started |
| `Tracking resumed` | Tracking is on |
| `Tracking paused` | Tracking is off — they may have paused it |
| `Camera started: app=...` | At least one event was captured |
| `Failed to spawn log stream process` | Likely no Full Disk Access or permission issue |

**Frontend vs backend:** Frontend (JavaScript) log lines are prefixed with `[frontend]`; all other lines are from the backend (Rust). To show only frontend errors (e.g. UI or API failures):

```bash
grep "\[frontend\]" ~/Library/Logs/com.webcamtracker.app/*.log
```

If you see `detected subsystem=controlcenter` on **Ventura or older**, the app may have defaulted to the wrong subsystem (e.g. no camera use in the last 5 minutes at startup). **Fix:** Have them open Photo Booth or FaceTime for ~10 seconds, then **quit and restart Webcam Tracker**.

---

## Step 4: Verify which subsystem is correct (optional)

Run these **while the customer has the camera in use** (e.g. Photo Booth or FaceTime open). The first command that returns a number &gt; 0 is the right subsystem for their Mac:

```bash
# Sonoma 14+
log show --last 5m --predicate 'subsystem == "com.apple.controlcenter" AND eventMessage CONTAINS "activeCameraAttributions"' --info 2>&1 | grep -c "activeCameraAttributions"

# Some Ventura
log show --last 5m --predicate 'subsystem == "com.apple.SkyLight" AND eventMessage CONTAINS "camera status"' --info 2>&1 | grep -c "camera status"

# Older macOS
log show --last 5m --predicate 'subsystem == "com.apple.cameracapture"' --info 2>&1 | grep -c "startRunning"

# Fallback
log show --last 5m --predicate 'subsystem == "com.apple.cmio"' --info 2>&1 | grep -c "CMIODeviceStartStream"
```

Compare the result with what the app log said in Step 3. If they differ, a **restart after using the camera** often fixes it.

---

## Step 5: Collect logs (zip on Desktop)

If you need to review logs later, have the customer run:

```bash
zip -j ~/Desktop/webcam-tracker-logs_$(date +%Y%m%d_%H%M%S).zip ~/Library/Logs/com.webcamtracker.app/*
```

The zip will appear on their **Desktop**. They can send it to you (e.g. via email or secure link).

---

## Step 6: Check if any sessions were ever recorded

Have the customer run:

```bash
sqlite3 ~/Library/Application\ Support/com.webcamtracker.app/sessions.db "SELECT id, app_name, start_time, status FROM sessions ORDER BY start_time DESC LIMIT 10;"
```

- **Empty** → No events have been captured yet; focus on Full Disk Access, consent, and subsystem (Steps 1–4).
- **Rows with old dates only** → Something changed (e.g. macOS update, FDA revoked). Try restart and re-check FDA.
- **Rows with `status = running`** → May have orphaned sessions; the app normally recovers these on next launch.

---

## Step 7: Full reset (last resort)

If nothing else works:

1. Have the customer **quit Webcam Tracker** completely.
2. Run:

```bash
rm -f ~/.webcam-tracker-consent
rm -f ~/Library/Application\ Support/com.webcamtracker.app/sessions.db
```

3. Have them open **Webcam Tracker** again, complete onboarding (consent + Full Disk Access if shown), then open a camera app (e.g. Photo Booth) and confirm that a session appears in the app.

---

## Most likely causes (in order)

1. **Full Disk Access not granted** — App can’t read system logs. Enable in System Settings and restart the app.
2. **Wrong subsystem detected** — No camera was in use in the 5 minutes before launch, so detection defaulted incorrectly. Use camera briefly, then restart the app.
3. **Tracking is paused** — Customer toggled pause. Check the app UI and logs for “Tracking paused.”
4. **macOS update** — Upgrade (e.g. Ventura → Sonoma) can change which subsystem is used. Restart the app after the update.
5. **Consent never given** — Missing `~/.webcam-tracker-consent`. Have them complete the welcome flow.

---

## Checklist for the call

- [ ] Noted macOS version (`sw_vers`)
- [ ] Confirmed Full Disk Access for **Webcam Tracker** (System Settings) and app restarted after enabling
- [ ] Checked consent file exists (`~/.webcam-tracker-consent`)
- [ ] Reviewed app logs (`~/Library/Logs/com.webcamtracker.app/`)
- [ ] If needed: had customer zip logs to Desktop and send
- [ ] If still broken: tried “use camera app → quit → restart Webcam Tracker”
- [ ] If still broken: considered full reset (remove consent file + DB, re-onboard)
