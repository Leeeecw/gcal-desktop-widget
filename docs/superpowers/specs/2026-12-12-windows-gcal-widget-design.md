# Design Document: Windows Google Calendar Desktop Month Widget

## 1. Intent & Why
Google does not provide an official Google Calendar desktop widget for Windows. The user wants a personal, lightweight Windows desktop widget that looks and behaves like a translucent monthly wall calendar on the desktop, supports browsing previous and next months, and allows viewing, adding, and editing Google Calendar events directly without opening a browser.

## 2. Work Size
**Project** — greenfield Windows desktop application combining a custom monthly calendar grid (with multi-day spanning bars), Google OAuth 2.0 + Calendar API v3 CRUD, Windows Credential Manager secret storage, and Windows DWM Acrylic + desktop Z-order management.

## 3. Goals (v1)
- **Monthly calendar view with multi-day spanning bars**:
  - Full monthly grid (Sunday-first, including leading/trailing days of adjacent months) with today highlighted.
  - Month navigation controls: Previous month (`<`), Next month (`>`), and Today (`오늘`).
  - **Multi-day & overnight spanning bars**: Multi-day all-day events and timed events spanning multiple dates render as continuous horizontal bars across covered day cells within each week row, wrapping cleanly across week boundaries with deterministic lane packing and a `+N` overflow indicator per cell when crowded.
- **Direct Google Calendar CRUD (in-window)**:
  - Fetch events for the visible calendar grid window (`timeMin` / `timeMax`, `singleEvents=true` so recurring instances appear accurately).
  - Add, edit, and delete events directly inside the main window (inline drawer or in-window modal) with reliable Korean IME input.
  - Event form fields: **Title**, **Start Date + End Date**, **All-day toggle**, **Start/End time** (when not all-day), and optional **Memo**.
  - Correctly converts between inclusive UI end dates and Google Calendar API's exclusive `end.date` for all-day events so editing a multi-day event never truncates its duration.
- **Single-window Acrylic desktop widget**:
  - Single frameless top-level window with live Windows DWM frosted backdrop blur (Acrylic).
  - Hidden from Taskbar and `Alt+Tab` (`WS_EX_TOOLWINDOW`), kept behind normal application windows at the bottom of the Z-order (`HWND_BOTTOM` / `WM_WINDOWPOSCHANGING`).
  - Best-effort `Win + D` ("Show Desktop") resilience using top-level Windows event hooks / Z-order restoration, explicitly accepting occasional brief flicker or Windows 11 24H2+ edge cases in trade for live Acrylic blur and reliable in-window Korean IME. Clicking the system tray icon immediately restores the window if ever hidden.
  - Draggable and resizable when unlocked; persists window position, size, and lock state across restarts.
  - System tray icon menu: Show/Restore, Lock/Unlock position, Refresh now, Start with Windows toggle, Reconfigure / Sign out, Quit.
- **Google OAuth 2.0 & Secure Credential Storage**:
  - Personal-use Google Cloud Desktop OAuth 2.0 Authorization Code flow with PKCE and local loopback redirect (`http://127.0.0.1:<ephemeral_port>`) via the default system browser.
  - First-run in-app setup lets the user import their downloaded Google Cloud Desktop `client_secret.json` via a native file dialog (or enter Client ID / Client Secret directly).
  - Both OAuth client credentials (`client_id`, `client_secret`) and OAuth tokens (`access_token`, `refresh_token`) are stored exclusively in **Windows Credential Manager** (never copied or persisted as plaintext files in `%APPDATA%` or git).
  - Visible inline status banner and one-click re-login button when offline, rate-limited, or when a Testing-mode refresh token expires after 7 days.
- **Sync & Startup Cache**:
  - Automatic sync every 5 minutes while running, manual refresh button, and immediate refresh after any create/update/delete.
  - Local read-only display cache of the last fetched month (non-secret event data) so the calendar renders immediately on startup before the network sync completes.

## 4. Non-Goals (v1)
- **Recurring rule (`RRULE`) editor**: Creating or modifying recurrence rules is out of scope. Recurring instances appear via `singleEvents=true`; clicking a recurring instance shows a clear note that editing applies to that single occurrence (with an optional link to open Google Calendar in the browser for series-wide edits). *(Our call)*
- **Multiple / shared calendar management UI**: Primary calendar (`calendarId = "primary"`) only in v1. *(Our call)*
- **Offline editing & sync conflict resolution**: Writes require network access and surface explicit errors on failure. *(Our call)*
- **Public multi-user distribution / Google OAuth app verification**: Personal-use only; includes a clear Korean setup guide for creating a personal Google Cloud OAuth Desktop client and switching to "In Production" to avoid 7-day refresh token expiration.
- **Reminders/notifications, attendees, attachments, Google Tasks**.

## 5. Anti-Goals (Failure Conditions)
- Silent data loss or truncation when editing multi-day or overnight events.
- Silent sync freeze when OAuth tokens expire (7-day Testing limit) or network drops without alerting the user.
- Plaintext storage of OAuth tokens or client secrets in `%APPDATA%`, config files, or git.
- Widget getting permanently lost after `Win + D` with no automatic recovery or tray restore path.
- Heavy idle memory/CPU consumption or runaway polling loops hitting Google API rate limits.

## 6. Constraints
- **Development vs. Target OS**: Authored on Linux (`x86_64`), targeting Windows 10/11 (`x86_64`).
  - All Win32/DWM/Windows Credential Manager integrations must be isolated behind platform modules (`#[cfg(target_os = "windows")]`) with mockable traits so pure logic (`cargo test`, calendar/spanning-bar layout math, Google API serialization, date/timezone conversion) and frontend tests run cleanly on Linux.
  - Include a **GitHub Actions Windows build workflow** that compiles and uploads the Windows `.exe`/installer artifact, alongside clear Windows local build instructions.
- **Locale & Timezone**: Korean UI (`ko-KR`), Sunday-first calendar grid, local system timezone. *(Our call)*
- **Project Location**: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget` (new repository, since no active workspace is currently open).

## 7. Approaches Considered
1. **Tauri v2 (HTML/CSS/JS + Rust, Windows WebView2)** — **Selected by user**
   - Pros: Lightweight (~30–50MB RAM, <10MB binary), direct Win32/DWM API access in Rust, clean standalone Windows `.exe`.
   - Tradeoff: Requires Rust + Visual Studio C++ Build Tools for local Windows builds (mitigated via GitHub Actions Windows build workflow).
2. **Python (`pywebview` + web UI)** — Rejected
   - Pros: Minimal local toolchain if Python is already installed on Windows.
   - Tradeoff: Bulkier `.exe` packaging (PyInstaller) and occasional antivirus false positives.
3. **Electron (HTML/CSS/JS + Node.js)** — Rejected
   - Pros: Single language (JS/TS) across UI and backend.
   - Tradeoff: ~90MB binary and ~120MB+ RAM is too heavy for an always-on desktop widget.

## 8. Decisions Made
### User Decisions
- Target platform: Windows desktop.
- Form factor: Monthly desktop calendar widget with previous/next month navigation.
- Core features: View, add, and edit Google Calendar events via Google Calendar API + OAuth.
- Stack: **Tauri v2**.
- Window model (**1b**): Single frameless top-level window with live Acrylic frosted blur and in-window editing (accepting occasional `Win + D` flicker / Win11 24H2+ edge cases in trade for live blur and reliable Korean IME).
- Multi-day rendering (**2b**): Continuous horizontal spanning bars across covered day cells in each week row.

### Our Calls (Please Check While Reading)
- **Event Delete + Today Button + Optional Memo**: Included in v1 alongside add/edit and month navigation.
- **Start Date + End Date Editor**: Always expose both start and end dates in the add/edit form to prevent silent truncation of multi-day or overnight events.
- **No Plaintext Client Secret**: First-run in-app import of `client_secret.json` (or manual Client ID/Secret entry) saved directly into Windows Credential Manager alongside OAuth tokens—never stored in plaintext in `%APPDATA%`.
- **v1 Scope Limits**: Primary calendar only; single-event create/edit (`singleEvents=true` for viewing recurring instances); 5-minute auto-sync + startup read-only cache.
- **Locale & Defaults**: Korean UI (`ko-KR`), Sunday-first week grid, local system timezone, system tray controls (including position lock and "Start with Windows" toggle).
- **Repo Location & CI**: New repo at `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget` with a GitHub Actions workflow for Windows builds.

## 9. Left to the Builder
- Exact Rust crates and Tauri v2 plugins (e.g., `tauri-plugin-dialog`, `tauri-plugin-autostart`, `tauri-plugin-opener`, `window-vibrancy`, `keyring`, `reqwest`, `windows`) and frontend tooling (e.g., Vite + TypeScript + CSS/Tailwind).
- Internal module boundaries, Tauri IPC command contracts, and lane-packing algorithm details for multi-day spanning bars.
- Exact Win32 `WS_EX_TOOLWINDOW`, bottom Z-order pinning, and `SetWinEventHook` / tray-restore implementation for Windows 10 and Windows 11 24H2+.
- Visual styling tokens (translucent Acrylic tint, contrast, light/dark adaptability, inline vs. modal editor transitions).
- Exact GitHub Actions YAML steps for producing Windows build artifacts.
