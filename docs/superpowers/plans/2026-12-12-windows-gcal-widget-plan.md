# Windows Google Calendar Desktop Month Widget Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a lightweight Windows desktop monthly Google Calendar widget in Tauri v2 featuring a single frameless Acrylic window, multi-day spanning event bars, in-window event CRUD, and Windows Credential Manager OAuth storage.

**Architecture:** A vanilla TypeScript + Vite frontend handles the Korean monthly calendar grid, adaptive event lanes, in-window editing and setup, and five-minute sync. A Rust Tauri v2 backend owns Google OAuth 2.0 PKCE loopback auth, Calendar API v3 calls, Windows Credential Manager, a display cache tied to the active login, system tray controls, and Windows-only (`#[cfg(target_os = "windows")]`) DWM Acrylic, bottom Z-order and `Win + D` recovery hooks.

**Tech Stack:** Tauri v2, Rust (`reqwest`, `tokio`, `chrono`, `keyring`, `window-vibrancy`, `windows`, `tauri-plugin-dialog`, `tauri-plugin-opener`, `tauri-plugin-autostart`), `chrono-tz` for deterministic tests, TypeScript 5, Vite 5, Vitest 2, GitHub Actions (`windows-latest`).

**Spec:** [windows_gcal_widget_design.md](file:///home/makise0314/.gemini/antigravity/brain/9abd7881-d572-4c95-bdd8-775c8b632bd9/windows_gcal_widget_design.md)

## Global Constraints
- Target runtime: Windows 10/11 (`x86_64`) via Tauri v2 WebView2; repository root at `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget`.
- Current authoring environment is Linux with Node `v18.19.1` / npm `9.2.0` and **no local Rust/Cargo/WebKitGTK** installed: frontend unit tests (`npm test`) and production bundle (`npm run build`) MUST pass on Node 18 on Linux; all Rust `cargo test` and Windows `.exe` bundling run via GitHub Actions `windows-latest` or the user's Windows PC.
- All Win32/DWM/Windows-specific code MUST stay behind `#[cfg(target_os = "windows")]` so non-Windows builds and tests compile cleanly.
- Single frameless top-level window (**1b**): live DWM Acrylic blur, hidden from Taskbar and `Alt+Tab` (`WS_EX_TOOLWINDOW`), bottom Z-order, best-effort `Win + D` recovery + tray restore.
- Multi-day rendering (**2b**): continuous horizontal spanning bars across week rows with lane packing and `+N` overflow.
- Strict no-plaintext secrets: OAuth `client_id`, `client_secret`, `access_token`, and `refresh_token` are stored exclusively in Windows Credential Manager (`SecretStore`), never written to `%APPDATA%` or committed to git.
- UI language `ko-KR`, Sunday-first calendar grid, local system timezone, primary calendar (`"primary"`) only, 5-minute auto-sync + manual refresh + immediate refresh after writes.

## Review Focus
1. **Google all-day exclusive `end.date` off-by-one & multi-day truncation:** A 1-day all-day event (`2026-12-12` to `2026-12-13` exclusive) must render only on `12/12` and show `startDate = endDate = 2026-12-12` in the editor; editing a 3-day event (`12/14`–`12/16`, API `end.date = 2026-12-17`) must preserve all 3 days. *(Pinned in Tasks 2 & 3)*
2. **Exact midnight and overnight events** — A 12/14 22:00 start ending at local 12/15 00:00:00 covers only 12/14. Endings at 00:00:00.001, 00:00:30 or 02:00 also cover 12/15. Preserve the real end date and precision through editing and caching. *(Tasks 1–3, 5–7)*
3. **Testing-mode OAuth expiry** — A refresh returning `invalid_grant` for the current login must set `AuthStatus::Expired`, remove that login's tokens and event data, retain the client credentials and show `다시 로그인`. *(Tasks 4–7)*
4. **Malformed or wrong-type `client_secret.json` (e.g., `"web"` instead of `"installed"`):** Importer must validate the `"installed"` Desktop schema and return a clear Korean error without modifying Windows Credential Manager. *(Pinned in Task 4)*
5. **Reachable window** — On startup, display changes and tray restore, the full draggable header must fit within an active work area. Recover visibility and bottom Z-order after `Win + D`. *(Task 6)*
6. **Account isolation** — Clear the previous display, drafts and disk cache on sign-out or account replacement. Only a matching active login may use offline data. *(Tasks 4–7)*
7. **Late responses** — A stale request may change neither screen nor disk, even when the user returns to the original month. *(Tasks 6–7)*
8. **Refresh continuity** — Keep the current grant's refresh token when the response omits it. Accept a replacement only for the same active login. *(Tasks 4–5)*
9. **Small window** — At 380×340 with a banner and six weeks, every date and its hidden events must remain reachable. *(Tasks 2, 7–8)*

---

## File Structure Overview

- `package.json`, `package-lock.json`, `tsconfig.json`, `vite.config.ts`, `index.html` — Node 18 compatible Vite 5 + TS 5 + Vitest 2 workspace with a local Tauri v2 CLI.
- `src-tauri/icons/icon.ico`, `src-tauri/icons/icon.png` — User-selected Windows application and tray artwork. Keep both files in source control.
- `src/types/calendar.ts` — Shared frontend types matching Rust serde JSON contracts.
- `src/calendar/grid.ts` — Sunday-first month matrix, month navigation, and grid `timeMin`/`timeMax` bounds.
- `src/calendar/spanning.ts` — Event date-span calculation, week-row bar splitting, greedy lane packing, and `+N` overflow counting.
- `src/calendar/eventForm.ts` — Edit full-precision local times and produce only the changed fields. Rust handles Google date and timestamp encoding.
- `src/api/bridge.ts`, `src/api/syncState.ts` — Typed Tauri calls and coordination of cached reads, live results and refreshes.
- `src/ui/monthView.ts`, `src/ui/eventModal.ts`, `src/ui/setupModal.ts`, `src/ui/resize.ts`, `src/styles.css`, `src/main.ts` — Korean calendar, editing and login dialogs, frameless resize handles and a five-minute sync controller.
- `src-tauri/src/models.rs`, `tests/fixtures/ipc.json` — Shared IPC examples with camelCase object fields and snake_case status and error values.
- `src-tauri/src/credentials.rs` — `SecretStore` trait, Windows-native `KeyringSecretStore` with separate token entries, `InMemorySecretStore` for tests, and `client_secret.json` validator.
- `src-tauri/src/oauth.rs` — PKCE S256, loopback `127.0.0.1:0` callback server, token exchange, and refresh with `AuthExpired` detection.
- `src-tauri/src/gcal.rs` — Google Calendar API v3 client with full pagination for `list`, event writes, automatic token refresh and error classification.
- `src-tauri/src/cache.rs` — A single versioned display cache scoped to the current login and month. Store window preferences separately and restore them against monitor work areas.
- `src-tauri/src/win_desktop.rs` — Windows-only Acrylic blur, `WS_EX_TOOLWINDOW`, bottom Z-order, `SetWinEventHook` `Win + D` recovery, and restore.
- `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/main.rs` — Tauri IPC, tray menu and app bootstrap. The main window listener in `lib.rs` owns geometry persistence.
- `.github/workflows/windows-build.yml`, `README.md` — Automated Windows CI build + Korean Google Cloud OAuth and usage guide.

---

### Task 1: Project Scaffold, Tooling & Shared Data Contracts

**Files:**
- Create: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget/package.json`
- Create: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget/tsconfig.json`
- Create: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget/vite.config.ts`
- Create: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget/index.html`
- Create: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget/.gitignore`
- Create: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget/src/types/calendar.ts`
- Create: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget/src-tauri/Cargo.toml`
- Create: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget/src-tauri/tauri.conf.json`
- Include the supplied `src-tauri/icons/icon.ico` and `src-tauri/icons/icon.png`.
- Create: `src-tauri/src/lib.rs`, `tests/fixtures/ipc.json`, `package-lock.json` (generated by npm).
- Create: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget/src-tauri/capabilities/default.json`
- Create: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget/src-tauri/build.rs`
- Create: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget/src-tauri/src/main.rs`
- Create: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget/src-tauri/src/models.rs`
- Test: `/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget/tests/smoke.test.ts`

**Interfaces:**
- Produces (`src/types/calendar.ts`):
  - `CalendarEvent`: `{ id: string; title: string; allDay: boolean; startDate: string; endDate: string; startTime?: string; endTime?: string; memo: string; colorId?: string; isRecurringInstance: boolean; htmlLink?: string; }`. All-day dates are inclusive. Timed events keep the actual local start and exclusive end dates. Require both times as `HH:mm:ss[.fraction]` for timed events. Preserve fractional precision and omit both times for all-day events.
  - `EventInput`: `{ title: string; allDay: boolean; startDate: string; endDate: string; startTime?: string; endTime?: string; memo: string; }`
  - `EventEndpoint`: `{ date: string; time?: string }`. A missing time denotes an all-day boundary. `EventPatch`: `{ title?: string; memo?: string; start?: EventEndpoint; end?: EventEndpoint }`. All-day end dates stay inclusive until Rust builds the Google request.
  - `AuthState`: `{ status: 'needs_credentials' | 'signed_out' | 'signed_in' | 'expired'; sessionId?: string; lastRequestId?: number; email?: string; message?: string; }`. Include `sessionId` and `lastRequestId` only when signed in. The former is a random, non-secret local identifier for one login. The latter seeds the frontend counter after a WebView reload.
  - `ViewRequest`: `{ sessionId: string; monthKey: string; requestId: number }`. Use `YYYY-MM` and a strictly increasing safe integer. Rust keeps the current request in memory.
  - `WindowPrefs`: `{ x: number; y: number; width: number; height: number; locked: boolean; }`. Store signed physical desktop coordinates and logical window dimensions.
  - `AppErrorKind`: `'auth_expired' | 'offline' | 'rate_limited' | 'invalid_credentials' | 'api_error'`
  - `ApiErrorPayload`: `{ kind: AppErrorKind; message: string }`
- In `src-tauri/src/models.rs` derive `Serialize` and `Deserialize`. Put `#[serde(rename_all = "camelCase")]` on all IPC structs, including `ViewRequest`, `EventEndpoint` and `EventPatch`. Omit absent optional fields with `#[serde(skip_serializing_if = "Option::is_none")]` to match the optional TypeScript fields.
- Put `#[serde(rename_all = "snake_case")]` on **each** of the two enums. Type `AuthState.status` as `AuthStatus` and `ApiErrorPayload.kind` as `AppErrorKind`. Keep `expired` (state) distinct from `auth_expired` (error). [Serde naming rules](https://serde.rs/container-attrs.html)

```rust
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthStatus { NeedsCredentials, SignedOut, SignedIn, Expired }

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppErrorKind { AuthExpired, Offline, RateLimited, InvalidCredentials, ApiError }
```

- [ ] **Step 1: Initialize git repo and copy approved design/plan docs into `docs/superpowers/`**

Create the project directory if missing. Reuse any existing checkout and preserve its files, including `src-tauri/icons/`. Run the following from WSL.

```bash
project=/home/makise0314/.gemini/antigravity/scratch/gcal-desktop-widget
mkdir -p "$project" && cd "$project" || exit 1
if [ ! -e .git ]; then git init -b main; fi
mkdir -p docs/superpowers/specs docs/superpowers/plans src-tauri/icons
```

Ignore `node_modules/`, `dist/`, `src-tauri/target/`, `client_secret*.json` and `.env*`. Copy the approved design and this plan to `docs/superpowers/specs/2026-12-12-windows-gcal-widget-design.md` and `docs/superpowers/plans/2026-12-12-windows-gcal-widget-plan.md`.

Use the supplied conversions of `calendar_widget_monochrome_flat_icon_1797051128218.jpg`. If the icons are missing, extract only `src-tauri/icons/icon.ico` and `src-tauri/icons/icon.png` from `windows_gcal_widget_plan_and_icons.zip` into the project root, preserving their relative paths. Keep any existing files intact. Verify the ICO (16–256 px) and PNG (1024×1024 RGBA) before the first Rust build. [Windows icon lookup](https://docs.rs/tauri-build/latest/src/tauri_build/lib.rs.html)

```bash
test -s src-tauri/icons/icon.ico && test -s src-tauri/icons/icon.png || exit 1
git add src-tauri/icons/icon.ico src-tauri/icons/icon.png
```

- [ ] **Step 2: Create Node 18 compatible `package.json`, `tsconfig.json`, `vite.config.ts`, `index.html`, and `src/types/calendar.ts`**

Pin `"vite": "^5.4.0"`, `"vitest": "^2.1.0"`, `"typescript": "^5.6.0"`, `"@tauri-apps/api": "^2.1.0"`, `"@tauri-apps/plugin-dialog": "^2.0.0"`, `"@tauri-apps/plugin-opener": "^2.0.0"` so `npm install` and `vitest` run cleanly on Node `v18.19.1`. Add scripts: `"dev": "vite"`, `"build": "tsc --noEmit && vite build"`, `"test": "vitest run"`.

Add `"@tauri-apps/cli": "^2.0.0"` to `devDependencies` and `"tauri": "tauri"` to `scripts`. Commit `package-lock.json` so CI and local builds use the same CLI. Enable `resolveJsonModule` in `tsconfig.json` and include `tests/` in type checking.

- [ ] **Step 3: Configure the Rust crate, Windows icons, installer and IPC models**

Keep `gcal-desktop-widget` as the Cargo package and the sole executable. Give the library the distinct name `gcal_desktop_widget_lib` to avoid Windows debug-symbol filename collisions. This follows the [Tauri v2 template](https://github.com/tauri-apps/create-tauri-app/blob/dev/templates/_base_/src-tauri/Cargo.toml.lte) and [Cargo issue 8519](https://github.com/rust-lang/cargo/issues/8519). Keep `gcal-desktop-widget.exe` in the CI paths.

Merge this extract into `src-tauri/Cargo.toml`. Preserve the other dependencies and merge entries into existing tables. Task 4 adds the Windows-specific keyring dependency.

```toml
[package]
name = "gcal-desktop-widget"
version = "0.1.0"
edition = "2021"

[lib]
name = "gcal_desktop_widget_lib"
path = "src/lib.rs"
crate-type = ["staticlib", "cdylib", "rlib"]

[[bin]]
name = "gcal-desktop-widget"
path = "src/main.rs"

[build-dependencies]
tauri-build = { version = "2" }

[dependencies]
tauri = { version = "2", features = ["tray-icon"] }
chrono = { version = "0.4", features = ["clock"] }

[dev-dependencies]
chrono-tz = "0.10"
```

In `src-tauri/src/lib.rs` declare `pub mod models;` and a public `pub fn run()` entry point. Add each module to `lib.rs` when creating it so Cargo discovers its tests. Keep `src-tauri/src/main.rs` limited to starting the library.

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    gcal_desktop_widget_lib::run();
}
```

Merge these sections into `src-tauri/tauri.conf.json` alongside the application identifier. Use Vite port 5173 with `strictPort: true`. NSIS produces a Windows installer with an `.exe` extension. [Tauri build settings](https://v2.tauri.app/start/frontend/vite/) · [Bundle settings](https://v2.tauri.app/reference/config/#bundleconfig)

```json
{
  "build": {
    "beforeDevCommand": "npm run dev",
    "devUrl": "http://localhost:5173",
    "beforeBuildCommand": "npm run build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [{
      "label": "main",
      "decorations": false,
      "resizable": true,
      "transparent": true,
      "skipTaskbar": true,
      "width": 520,
      "height": 460,
      "minWidth": 380,
      "minHeight": 340
    }]
  },
  "bundle": {
    "active": true,
    "targets": ["nsis"],
    "icon": ["icons/icon.ico", "icons/icon.png"]
  }
}
```

Scope `src-tauri/capabilities/default.json` to the `main` window. The frontend needs separate [move and resize permissions](https://v2.tauri.app/reference/acl/core-permissions/). The Rust listener in Task 6 handles all geometry writes.

```json
{
  "identifier": "main-capability",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "core:window:allow-start-dragging",
    "core:window:allow-start-resize-dragging",
    "dialog:allow-open",
    "opener:allow-open-url",
    "autostart:default"
  ]
}
```

- [ ] **Step 4: Write smoke test in `tests/smoke.test.ts` and verify toolchain**

```ts
import { describe, it, expect } from 'vitest';
import type { CalendarEvent } from '../src/types/calendar';

describe('scaffold smoke test', () => {
  it('supports CalendarEvent contract shape', () => {
    const ev: CalendarEvent = {
      id: '1', title: '테스트', allDay: true,
      startDate: '2026-12-12', endDate: '2026-12-12',
      memo: '', isRecurringInstance: false,
    };
    expect(ev.startDate).toBe('2026-12-12');
  });
});
```

Save this shared example as `tests/fixtures/ipc.json`.

```json
{
  "statuses": ["needs_credentials", "signed_out", "signed_in", "expired"],
  "errors": ["auth_expired", "offline", "rate_limited", "invalid_credentials", "api_error"],
  "authState": { "status": "signed_in", "sessionId": "test-login-a", "lastRequestId": 0 },
  "expiredError": { "kind": "auth_expired", "message": "다시 로그인해 주세요." },
  "event": {
    "id": "1", "title": "테스트", "allDay": true,
    "startDate": "2026-12-12", "endDate": "2026-12-12",
    "memo": "", "isRecurringInstance": false
  }
}
```

- In `models.rs` tests load `include_str!("../../tests/fixtures/ipc.json")`. Serialize the four `AuthStatus` and five `AppErrorKind` variants in declaration order and compare with the two arrays. Round-trip the three objects through their concrete Rust types and compare JSON values, including the omitted optional fields.
- In `tests/smoke.test.ts` import the same JSON, compare its arrays to typed `AuthState["status"][]` and `AppErrorKind[]` expectations and check the event fields. In Task 7 feed `expiredError` into the real banner mapper.

Run `npm install && npm test` on Linux and `cargo test --manifest-path src-tauri/Cargo.toml models` on Windows. Confirm both suites discover their contract tests. A value of `signedIn` or `authExpired` on the wire must fail.

On Windows run `cargo metadata --manifest-path src-tauri/Cargo.toml --no-deps --format-version 1`. Verify the library target is `gcal_desktop_widget_lib` and the binary target is `gcal-desktop-widget`. Build both together in the MSVC debug profile with `cargo build --manifest-path src-tauri/Cargo.toml --lib --bin gcal-desktop-widget` and check for output-file collision diagnostics.

- [ ] **Step 5: Commit**

```bash
git add .
git commit -m "chore: scaffold Tauri v2 project and shared calendar contracts"
```

---

### Task 2: Month Grid & Multi-Day Spanning Bar Layout Engine

**Files:**
- Create: `src/calendar/grid.ts`
- Create: `src/calendar/spanning.ts`
- Test: `tests/grid.test.ts`
- Test: `tests/spanning.test.ts`

**Interfaces:**
- Consumes: `CalendarEvent` from `src/types/calendar.ts`
- Produces (`src/calendar/grid.ts`):
  - `GridDay`: `{ dateStr: string; day: number; isCurrentMonth: boolean; isToday: boolean; }`
  - `MonthGrid`: `{ year: number; month: number; weeks: GridDay[][]; rangeStart: string; rangeEndExclusive: string; }` (`month` is 1–12; `weeks` is 5 or 6 rows of 7 `GridDay` Sunday–Saturday; `rangeStart` is first cell `YYYY-MM-DD`; `rangeEndExclusive` is day after last cell `YYYY-MM-DD`)
  - `buildMonthGrid(year: number, month: number, todayStr: string): MonthGrid`
  - `shiftMonth(year: number, month: number, delta: number): { year: number; month: number }`
  - `formatLocalDate(date: Date): string` (`YYYY-MM-DD`)
  - `addDays(dateStr: string, days: number): string`
  - `compareDates(a: string, b: string): number`
- Produces (`src/calendar/spanning.ts`):
  - `SpanningBar`: `{ event: CalendarEvent; startCol: number; span: number; lane: number; continuesLeft: boolean; continuesRight: boolean; }` (`startCol` 0–6, `span` 1–7)
  - `WeekLayout`: `{ bars: SpanningBar[]; overflowByCol: number[]; }`. Count each unplaced event once per covered day, even when no lane fits.
  - `computeEffectiveEndDate(event: CalendarEvent): string` returns the last date to paint. Use this for clipping, overflow and the day list. Preserve the original event for the editor.
  - `laneCapacity(rowHeight: number, reserved: number, pitch: number): number` returns 0–3 for the measured week row in CSS pixels.
  - `layoutWeekEvents(weekDays: GridDay[], events: CalendarEvent[], maxLanes: number): WeekLayout`

- [ ] **Step 1: Write failing tests in `tests/grid.test.ts` and `tests/spanning.test.ts`**

`tests/grid.test.ts` assertions:
- `buildMonthGrid(2026, 12, '2026-12-12')`: Dec 1 2026 is Tuesday → first cell is `'2026-11-29'` (Sunday), last cell is `'2027-01-02'` (Saturday), 5 weeks, `rangeStart === '2026-11-29'`, `rangeEndExclusive === '2027-01-03'`, `'2026-12-12'` has `isToday === true`.
- `buildMonthGrid(2024, 2, '2024-02-29')`: leap year includes `'2024-02-29'`.
- `shiftMonth(2026, 12, 1)` → `{ year: 2027, month: 1 }`; `shiftMonth(2026, 1, -1)` → `{ year: 2025, month: 12 }`.

`tests/spanning.test.ts` assertions (covering Review Focus #1 and #2):
- Single-day all-day event (`2026-12-12`..`2026-12-12`) renders with `startCol: 6, span: 1, continuesLeft: false, continuesRight: false`.
- 3-day trip (`2026-12-14`..`2026-12-16`) in week `2026-12-13..2026-12-19` renders single bar `startCol: 1, span: 3, lane: 0`.
- Week-wrapping event (`2026-12-11`..`2026-12-15`) produces `startCol: 5, span: 2, continuesRight: true` in week 1 (`12/6..12/12`) and `startCol: 0, span: 3, continuesLeft: true` in week 2 (`12/13..12/19`).
- From `2026-12-14 22:00:00` to `2026-12-15 00:00:00` or `00:00:00.000`, paint one day. At `00:00:00.001`, `00:00:30` or `02:00:00`, paint both days. Every case keeps the editor end date at `2026-12-15`. Test clipping across Saturday/Sunday as well.
- With 22 pixels reserved and a 16-pixel lane pitch, row heights 37, 38, 54 and 70 yield 0, 1, 2 and 3 lanes. Four overlapping events yield `+4`, `+3`, `+2` and `+1` respectively. With zero lanes, include every hidden multi-day segment on each day it spans.
- Lane packing & overflow: 4 overlapping events on `2026-12-14` with `maxLanes = 3` places 3 bars in lanes `0, 1, 2` and sets `overflowByCol[1] === 1`. Multi-day events pack before single-day events so spanning bars stay aligned.

- [ ] **Step 2: Run tests to verify they fail**

Run: `npm test`
Expected: FAIL (modules `grid.ts` and `spanning.ts` not found).

- [ ] **Step 3: Implement `src/calendar/grid.ts` and `src/calendar/spanning.ts`**

Run these helpers on validated local times and measured dimensions. Display labels may show only hours and minutes. The layout must use the full stored clock value.

```ts
export function computeEffectiveEndDate(event: CalendarEvent): string {
  const midnight = !event.allDay && /^00:00(?::00(?:\.0+)?)?$/.test(event.endTime ?? '');
  return midnight && event.endDate > event.startDate
    ? addDays(event.endDate, -1)
    : event.endDate;
}

export function laneCapacity(rowHeight: number, reserved: number, pitch: number): number {
  if (pitch <= 0 || rowHeight <= reserved) return 0;
  return Math.min(3, Math.floor((rowHeight - reserved) / pitch));
}
```

Use pure UTC-date arithmetic on `YYYY-MM-DD` strings (`Date.UTC(y, m - 1, d)`) so DST transitions never shift dates by ±1 day. In `layoutWeekEvents`, sort clipped week segments by `(startCol ASC, span DESC, allDay DESC, startTime ASC, id ASC)`, assign the lowest lane index `0..maxLanes-1` whose occupied bitmask doesn't overlap `[startCol, startCol + span)`, and increment `overflowByCol[c]` for each column of any unplaced event.

- [ ] **Step 4: Run tests to verify they pass**

Run: `npm test`
Expected: PASS (all grid and spanning tests pass).

- [ ] **Step 5: Commit**

```bash
git add src/calendar/grid.ts src/calendar/spanning.ts tests/grid.test.ts tests/spanning.test.ts
git commit -m "feat: add month grid and multi-day spanning bar layout engine"
```

---

### Task 3: Event Form Validation & Exclusive Date Mapping

**Files:**
- Create: `src/calendar/eventForm.ts`
- Test: `tests/eventForm.test.ts`

**Interfaces:**
- Consumes: `CalendarEvent`, `EventInput`, `EventPatch` from `src/types/calendar.ts`, `compareDates` from `src/calendar/grid.ts`
- Produces (`src/calendar/eventForm.ts`):
  - `EventFormValidation`: `{ ok: true; value: EventInput } | { ok: false; error: string }`
  - `createDefaultForm(dateStr: string): EventInput` (defaults to `allDay: true`, `startDate: dateStr`, `endDate: dateStr`, `startTime: '09:00'`, `endTime: '10:00'`, `memo: ''`)
  - `eventToForm(event: CalendarEvent): EventInput`
  - `validateEventForm(input: EventInput): EventFormValidation`
  - `buildEventPatch(original: CalendarEvent, input: EventInput): EventPatch` compares the original event with the validated form. Rust converts inclusive all-day dates exactly once in Task 5.

- [ ] **Step 1: Write failing tests in `tests/eventForm.test.ts`**

Assertions (covering Review Focus #1):
- `validateEventForm` rejects blank/whitespace title (`'제목을 입력해 주세요.'`), rejects `endDate < startDate` (`'종료 날짜는 시작 날짜보다 빠를 수 없습니다.'`), rejects timed same-day event with `endTime <= startTime` (`'종료 시간은 시작 시간보다 늦어야 합니다.'`), accepts overnight timed event (`startDate: '2026-12-14', startTime: '22:00', endDate: '2026-12-15', endTime: '02:00'`).
- `eventToForm` on a 3-day event (`2026-12-14`..`2026-12-16`) preserves both `startDate: '2026-12-14'` and `endDate: '2026-12-16'`.
- Hydrate an event ending at `00:00:30.125` and change only its title. The patch must omit both boundaries. Changing only the start must omit the end. A deliberate change from `00:00:30` to `00:00:00` must send the new end.
- Accept a same-day 30-second event from `00:00:00` to `00:00:30`. Converting between timed and all-day modes sends both boundaries. Test clearing the memo with an explicit empty string.

- [ ] **Step 2: Run tests to verify they fail**

Run: `npm test`
Expected: FAIL (`eventForm.ts` not found).

- [ ] **Step 3: Implement `src/calendar/eventForm.ts`**

Trim the title and omit times for all-day inputs. Allow `HH:mm` for new entries, defaulting missing seconds to zero. For timed edits retain the full local clock value until the corresponding control is changed. Compare normalized hours, minutes, seconds and fractions with zero padding. Never round a value to minutes to validate it.

Build the patch from the original snapshot and edited values. Preserve the original time when a user changes only its date. If the mode changes, send both endpoints. Otherwise include only the fields the user changed. Skip an empty patch and never send a visually adjusted end date to Google.

- [ ] **Step 4: Run tests to verify they pass**

Run: `npm test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/calendar/eventForm.ts tests/eventForm.test.ts
git commit -m "feat: preserve event precision and send changed fields only"
```

---

### Task 4: Rust Credential Store & `client_secret.json` Importer

**Files:**
- Create: `src-tauri/src/credentials.rs`
- Modify: `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `ApiErrorPayload` from `src-tauri/src/models.rs`
- Produces (`src-tauri/src/credentials.rs`):
  - `OAuthClientCredentials`: `{ pub client_id: String, pub client_secret: String }`
  - `OAuthTokens`: `{ pub access_token: String, pub refresh_token: Option<String>, pub expires_at_epoch: i64, pub session_id: String }`. This represents a complete local state after processing the response. Use a separate response type for Google's optional refresh token.
  - `pub trait SecretStore: Send + Sync`:
    - `fn load_client_credentials(&self) -> Result<Option<OAuthClientCredentials>, String>;`
    - `fn save_client_credentials(&self, creds: &OAuthClientCredentials) -> Result<(), String>;`
    - `fn clear_client_credentials(&self) -> Result<(), String>;`
    - `fn load_tokens(&self) -> Result<Option<OAuthTokens>, String>;`
    - `fn save_tokens(&self, tokens: &OAuthTokens) -> Result<(), String>;`
    - `fn clear_tokens(&self) -> Result<(), String>;`
  - `pub struct KeyringSecretStore` behind `#[cfg(target_os = "windows")]`, using service `"gcal-desktop-widget"` and the five independent entries below.
  - `pub struct InMemorySecretStore` behind `#[cfg(test)]`. Production builds must report a storage failure if Credential Manager is unavailable.
  - `pub fn parse_installed_client_secret_json(raw: &str) -> Result<OAuthClientCredentials, String>`

- [ ] **Step 1: Write Rust unit tests inside `#[cfg(test)] mod tests` of `src-tauri/src/credentials.rs`**

Tests (covering Review Focus #4):
- `parses_valid_installed_desktop_json`: accepts `{"installed":{"client_id":"cid","client_secret":"csec","redirect_uris":["http://localhost"]}}`.
- `rejects_web_app_json_with_korean_hint`: `{"web":{"client_id":"cid","client_secret":"csec"}}` returns `Err` mentioning `"데스크톱 앱(Desktop app)"`.
- `rejects_empty_client_id_or_secret`: returns `Err` when either field is blank.
- `in_memory_store_roundtrip_and_token_clear_preserves_client`: `clear_tokens()` removes tokens while `load_client_credentials()` still returns `Some(...)`.
- `session_survives_refresh_but_not_replacement` keeps the local login identifier on refresh and restart, removes it on sign-out and issues a new identifier on every interactive login. A malformed import changes neither the login nor the cache.
- `token_entries_fit_windows_limit` stores synthetic 2,048-byte access and 512-byte refresh values as two independent byte arrays. Check exact byte lengths, load both values unmodified, and reject a 2,561-byte entry before writing anything.
- `partial_save_never_returns_mixed_tokens` injects a failure during the second token write. A reader must never see values from different sign-ins.
- `windows_native_roundtrip` runs only on Windows. Write synthetic data under a unique test service, drop the store, reopen it through fresh entries, verify values and clear only the test service. Always clean up after the test.

- [ ] **Step 2: Implement `src-tauri/src/credentials.rs`**

Declare `pub mod credentials;` in `src-tauri/src/lib.rs`. Add the following Windows-only dependency to `src-tauri/Cargo.toml`. If the target table already exists, merge the dependency into it. [keyring 3.6.3 backend selection](https://docs.rs/keyring/3.6.3/keyring/)

```toml
[target.'cfg(target_os = "windows")'.dependencies]
keyring = { version = "=3.6.3", default-features = false, features = ["windows-native"] }
```

Use `keyring::Entry::new(service, key)` with `set_secret` and `get_secret`. Check each encoded byte length against the [Windows limit of 2,560 bytes](https://learn.microsoft.com/en-us/windows/win32/api/wincred/ns-wincred-credentialw) before changing any entry. Never truncate, log or persist secrets to files. [Binary entry API](https://docs.rs/keyring/3.6.3/keyring/struct.Entry.html#method.set_secret) · [Google token sizes](https://developers.google.com/identity/protocols/oauth2#size)

| Entry key | Byte representation | On refresh `invalid_grant` or `sign_out(false)` |
|---|---|---|
| `oauth_client` | UTF-8 JSON for the validated client ID and client secret only | Keep |
| `oauth_access_token` | Raw UTF-8 access token | Delete |
| `oauth_refresh_token` | Raw UTF-8 refresh token when present | Delete |
| `calendar_session_id` | Random, non-secret local identifier issued on interactive login | Delete |
| `oauth_expires_at_epoch` | Eight bytes from `i64::to_le_bytes` | Delete |

`save_tokens` accepts only a complete state. Task 5 merges a refresh response with its current grant before writing. Never pass a partial response directly to this method or serialize both tokens into one entry. Use a shared lock for the short read and write operations. Invalidate expiry first, write the separate values and session identifier, then write expiry last. A missing expiry or session identifier means there is no complete login. On a partial write failure, invalidate the incomplete state, discard its cache and report the error.

Ordinary access-token expiry triggers a refresh with the saved refresh token. On refresh `invalid_grant` clear token entries and set the current session to `AuthStatus::Expired`. Keep that state until a new login or explicit sign-out so the re-login banner remains visible.

Map `keyring::Error::NoEntry` to absence on read and success on delete. Propagate other failures with a Korean message that omits credential contents. `clear_tokens()` removes expiry, both tokens and `calendar_session_id`. Task 6 clears event data in the same transition. Only an explicit client reset removes `oauth_client`.

- [ ] **Step 3: Verify Rust code**

On Windows run `cargo test --manifest-path src-tauri/Cargo.toml credentials`. Confirm `windows_native_roundtrip` actually runs. Repeat the synthetic round trip across a process restart on the Windows desktop. Linux unit tests use the in-memory store. When Cargo is unavailable, leave the Rust checks pending for Task 8.

- [ ] **Step 4: Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/src/lib.rs src-tauri/src/credentials.rs
git commit -m "feat: add Credential Manager secret store and Desktop OAuth JSON parser"
```

---

### Task 5: Rust Google OAuth 2.0 PKCE Loopback & Calendar API v3 Client

**Files:**
- Create: `src-tauri/src/oauth.rs`
- Create: `src-tauri/src/gcal.rs`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes `SecretStore`, `OAuthClientCredentials`, `OAuthTokens` from `credentials.rs` and `CalendarEvent`, `EventInput`, `EventPatch`, `ApiErrorPayload` from `models.rs`.
- Produces (`src-tauri/src/oauth.rs`):
  - `pub struct PkcePair { pub verifier: String, pub challenge: String }`
  - `pub fn generate_pkce() -> PkcePair` (RFC 7636 `S256` base64url no-pad)
  - `pub fn build_authorize_url(client_id: &str, redirect_uri: &str, state: &str, challenge: &str) -> String` (scope `https://www.googleapis.com/auth/calendar.events`, `access_type=offline`, `prompt=consent`)
  - `pub async fn run_loopback_login<F: FnOnce(&str) -> Result<(), String>>(store: &dyn SecretStore, token_endpoint: &str, open_browser: F) -> Result<OAuthTokens, ApiErrorPayload>` binds `127.0.0.1:0`, verifies `state`, times out after 180s and returns a candidate login with a new random local session ID. Keep the Korean browser callback page. Only Task 6 may activate the candidate after confirming the login attempt is still current.
  - `ActiveGrant` binds the captured session ID to shared auth state and a per-login refresh lock. All Calendar requests, including retries, use this handle. It checks that the same session is still active before loading or changing credentials.
  - `pub async fn ensure_valid_access_token(http: &reqwest::Client, grant: &ActiveGrant, token_endpoint: &str) -> Result<String, ApiErrorPayload>` refreshes within 60 seconds of expiry and follows the rules below.
- Produces (`src-tauri/src/gcal.rs`):
  - `pub struct GcalClient { http: reqwest::Client, api_base: String, token_endpoint: String }`
  - Production wrappers pass `&chrono::Local` to conversion helpers generic over `Tz: chrono::TimeZone`. Use `chrono-tz` only inside `#[cfg(test)]` to inject named zones without changing the machine time zone. [Chrono Local](https://docs.rs/chrono/latest/chrono/struct.Local.html) · [Chrono-TZ](https://docs.rs/chrono-tz/latest/chrono_tz/)
  - `pub fn google_event_to_model(raw: GoogleEventRaw) -> Option<CalendarEvent>` converts Google's exclusive all-day `end.date` to an inclusive date. Parse each timed RFC 3339 instant, convert it to system local time and preserve the actual `YYYY-MM-DD` and `HH:mm:ss[.fraction]`. Set `isRecurringInstance = raw.recurring_event_id.is_some()`.
  - `model_input_to_google_body(input: &EventInput)` for inserts and `model_patch_to_google_body(patch: &EventPatch)` for updates both return `Result<serde_json::Value, ApiErrorPayload>`. Share one boundary encoder.
  - `pub async fn list_events(&self, grant: &ActiveGrant, time_min: &str, time_max: &str) -> Result<Vec<CalendarEvent>, ApiErrorPayload>` returns one complete result across all pages. `maxResults=2500` is the per-page limit.
  - `create_event(&self, grant: &ActiveGrant, input: &EventInput) -> Result<CalendarEvent, ApiErrorPayload>`
  - `update_event(&self, grant: &ActiveGrant, event_id: &str, patch: &EventPatch) -> Result<CalendarEvent, ApiErrorPayload>`
  - `delete_event(&self, grant: &ActiveGrant, event_id: &str) -> Result<(), ApiErrorPayload>`

- [ ] **Step 1: Write unit tests in `src-tauri/src/oauth.rs` and `src-tauri/src/gcal.rs`**

Tests (covering Review Focus #1 and #3):
- `oauth.rs`:
  - `pkce_challenge_matches_sha256_base64url`
  - `authorize_url_includes_required_offline_pkce_params`
  - `refresh_invalid_grant_returns_auth_expired_and_keeps_client_creds` (against local mock HTTP listener returning `400 {"error":"invalid_grant"}`)
  - `refresh_without_new_refresh_token_preserves_current_grant` exercises two consecutive successful refreshes without a new refresh token. A new login must never inherit a previous account's token.
  - `refresh_rotates_once_and_survives_restart` supplies a replacement, reopens the store, then refreshes with an omitted, null or blank value. The replacement survives all three responses.
  - `late_refresh_cannot_replace_or_expire_new_login` delays A's success and `invalid_grant` separately until B is signed in. Neither response may alter B's data. Concurrent refresh requests for one login share one exchange.
- `gcal.rs`:
  - `google_all_day_exclusive_end_converts_to_inclusive` (`2026-12-14`..`2026-12-17` → `startDate: "2026-12-14"`, `endDate: "2026-12-16"`)
  - `model_all_day_converts_to_exclusive_end_date` (`2026-12-12`..`2026-12-12` → `end.date: "2026-12-13"`)
  - `equal_all_day_dates_cannot_invert_range` clamps a malformed equal exclusive end and start to one visible day.
  - `local_midnight_preserves_seconds_and_fraction` injects `chrono_tz::Asia::Seoul`. `2026-12-14T15:00:00Z` converts to midnight on the 15th and paints only through the 14th. Endings at `15:00:30Z` and `15:00:00.001Z` must also paint the 15th. Verify the cache round trip and that a title-only PATCH omits `start` and `end`.
  - `dst_gap_and_fold_are_rejected` injects `chrono_tz::America::New_York`. Reject the nonexistent `2026-03-08 02:30:00` and ambiguous `2026-11-01 01:30:00` before making an API call. Check the two distinct Korean messages.
  - `offsets_are_resolved_per_endpoint` uses the same New York zone on `2026-03-08`. Expect `01:30:00-05:00` and `03:30:00-04:00`, exactly one hour apart. The tests must pass on Windows runners configured to UTC.
  - `recurring_event_id_sets_is_recurring_instance_true`
  - `rate_limit_429_maps_to_rate_limited_error`
  - `list_follows_page_tokens_even_after_empty_page` uses a local mock with pages `[A]`, `[]`, `[B]`, returning `nextPageToken` on the first two pages only. Expect exactly three requests, unchanged range and query options, the correct page tokens, and the ordered result `[A, B]`.
  - `list_single_page_without_token_stops` exercises a full page with no token and an empty result with no token. Each requires one request.
  - `list_repeated_page_token_fails` rejects a token cycle without making an unbounded number of requests.
  - `list_later_page_failure_returns_error` fails page two and verifies that the caller never receives a partial result.

- [ ] **Step 2: Implement `src-tauri/src/oauth.rs` and `src-tauri/src/gcal.rs`**

Register `pub mod oauth;` and `pub mod gcal;` in `lib.rs`.

**Renewing credentials.** Serialize refreshes per login with an async lock. Recheck the active grant and stored expiry after acquiring it, so a waiting call can reuse a completed refresh. Keep the shared state lock free during HTTP. After the response, recheck the login under that state lock before applying either success or failure. Discard results from retired sessions.

| Result for the active login | Required action |
|---|---|
| Refresh succeeds with a nonblank `refresh_token` | Save the new access token, expiry and replacement refresh token with the same `session_id`. |
| Refresh succeeds with missing, null or blank `refresh_token` | Reuse the current refresh token **before** calling `save_tokens`. Keep the same `session_id`. |
| Fresh interactive login | Generate a new session ID and use only that exchange's tokens. Never merge with the previous login. |
| Refresh returns `invalid_grant` | Invalidate the current session through Task 6, clear its tokens and display cache, preserve the client and show `다시 로그인`. |
| Network failure, rate limit or server error | Keep the last valid state and its cache. Report a retryable error. |

Use the [OAuth refresh rules](https://www.rfc-editor.org/rfc/rfc6749#section-6) and [Google desktop flow](https://developers.google.com/identity/protocols/oauth2/native-app#offline). Map connection errors to `offline` and HTTP `429` or `403 rateLimitExceeded` to `rate_limited`. On HTTP `401` use the same refresh lock to replace the rejected access token once, reusing a newer one if already issued. Retry the identical page once. A second `401` expires only the still-current grant.

**Saving dates and times.** Add one calendar day only to an all-day end sent to Google. Encode each timed endpoint with its own local date, full seconds, any fraction and the offset at that instant. Resolve the start and end independently in the system time zone. Reject invalid or ambiguous edited local times with a Korean validation message. For `PATCH /calendars/primary/events/{eventId}` omit unchanged endpoints entirely, including on title-only and memo-only edits. [Event boundaries](https://developers.google.com/workspace/calendar/api/v3/reference/events) · [Partial updates](https://developers.google.com/workspace/calendar/api/v3/reference/events/patch)

Use `chrono::NaiveDate` for all-day dates. For timed reads parse the supplied offset with `chrono::DateTime::parse_from_rfc3339`, then call `with_timezone(zone)` and format the local clock with `%H:%M:%S%.f`. For timed writes parse the edited local date and clock into `NaiveDateTime` and call this helper separately for each changed boundary. Map a failure to a Korean form error and keep the draft open. [Chrono time-zone mapping](https://docs.rs/chrono/latest/chrono/offset/type.MappedLocalTime.html)

```rust
use chrono::{LocalResult, NaiveDateTime, SecondsFormat, TimeZone};

fn encode_local<Tz: TimeZone>(zone: &Tz, wall: NaiveDateTime) -> Result<String, &'static str> {
    match zone.from_local_datetime(&wall) {
        LocalResult::Single(dt) => Ok(dt.to_rfc3339_opts(SecondsFormat::AutoSi, false)),
        LocalResult::None => Err("해당 지역에서 사용할 수 없는 시간입니다. 다른 시간을 선택해 주세요."),
        LocalResult::Ambiguous(_, _) => Err("두 번 나타나는 시간입니다. 다른 시간을 선택해 주세요."),
    }
}
```

Deserialize each response using the [Google Calendar events.list contract](https://developers.google.com/workspace/calendar/api/v3/reference/events/list).

```rust
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventsPage {
    #[serde(default)]
    items: Vec<GoogleEventRaw>,
    next_page_token: Option<String>,
}
```

1. Call `GET /calendars/primary/events` with `singleEvents=true`, `orderBy=startTime`, `maxResults=2500` and the grid's fixed RFC 3339 `timeMin` and `timeMax`, each with a time zone offset. Omit `pageToken` on the first request.
2. Append converted items to a local vector in response order. If `nextPageToken` is absent or empty, return the full vector. A short or empty `items` array does not end pagination on its own.
3. Track previously returned nonempty tokens in a `HashSet<String>`. Return `api_error` on repetition. Otherwise pass the opaque token unchanged as the next request's `pageToken` via the HTTP query builder. Keep all other parameters fixed and repeat.
4. Propagate request and decoding failures. Discard incomplete results. Keep only a matching active login's previously complete cache on transient failure. Task 6 checks the current request before writing any result.

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/lib.rs src-tauri/src/oauth.rs src-tauri/src/gcal.rs
git commit -m "feat: add Google OAuth PKCE loopback flow and Calendar API v3 client"
```

---

### Task 6: Rust Display Cache, Window Bounds Safety, Win32 Acrylic Layer & Tauri Commands

**Files:**
- Create: `src-tauri/src/cache.rs`
- Create: `src-tauri/src/win_desktop.rs`
- Create: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `models.rs`, `credentials.rs`, `oauth.rs`, `gcal.rs`
- Produces (`src-tauri/src/cache.rs`):
  - `pub struct MonitorWorkArea { pub x: i32, pub y: i32, pub width: u32, pub height: u32, pub scale: f64, pub primary: bool }`. Coordinates and sizes describe physical work areas excluding taskbars.
  - `pub fn clamp_window_prefs(prefs: WindowPrefs, monitors: &[MonitorWorkArea]) -> Option<WindowPrefs>` guarantees a reachable header on one active monitor. Return `None` if no usable area can be determined yet.
  - `pub fn load_window_prefs(app_dir: &Path) -> WindowPrefs` / `save_window_prefs(app_dir: &Path, prefs: &WindowPrefs) -> Result<(), String>`
  - `load_cached_month(app_dir: &Path, view: &ViewRequest) -> Result<Option<Vec<CalendarEvent>>, String>`, `save_cached_month(app_dir: &Path, view: &ViewRequest, events: &[CalendarEvent]) -> Result<(), String>` and `clear_event_cache(app_dir: &Path) -> Result<(), String>`. Keep event data separate from window preferences.
- Produces (`src-tauri/src/win_desktop.rs`):
  - `pub fn apply_desktop_widget_style(window: &tauri::WebviewWindow)` (on Windows: applies DWM Acrylic via `window_vibrancy::apply_acrylic`, sets `WS_EX_TOOLWINDOW` and strips `WS_EX_APPWINDOW`, pushes to `HWND_BOTTOM`, installs `SetWinEventHook` / subclass `WM_WINDOWPOSCHANGING` to keep bottom Z-order and re-show after `Win + D`; no-op on non-Windows)
  - `pub fn restore_desktop_widget(window: &tauri::WebviewWindow)` (unminimizes, shows, clamps onto visible monitor, sends to `HWND_BOTTOM` without stealing focus)
- Produces (`src-tauri/src/commands.rs` — Tauri IPC commands):
  - `get_auth_status() -> Result<AuthState, ApiErrorPayload>`
  - `import_client_secret_file(path: String) -> Result<AuthState, ApiErrorPayload>`
  - `save_client_credentials(client_id: String, client_secret: String) -> Result<AuthState, ApiErrorPayload>`
  - `start_oauth_login() -> Result<AuthState, ApiErrorPayload>`
  - `sign_out(clear_client: bool) -> Result<AuthState, ApiErrorPayload>`
  - `list_events(view: ViewRequest, time_min: String, time_max: String) -> Result<Vec<CalendarEvent>, ApiErrorPayload>`
  - `get_cached_events(view: ViewRequest) -> Result<Option<Vec<CalendarEvent>>, ApiErrorPayload>`
  - `create_event(session_id: String, input: EventInput) -> Result<CalendarEvent, ApiErrorPayload>`
  - `update_event(session_id: String, event_id: String, patch: EventPatch) -> Result<CalendarEvent, ApiErrorPayload>`
  - `delete_event(session_id: String, event_id: String) -> Result<(), ApiErrorPayload>`
  - `get_window_prefs() -> Result<WindowPrefs, ApiErrorPayload>`
  - `set_window_locked(locked: bool) -> Result<WindowPrefs, ApiErrorPayload>`
  - `restore_widget() -> Result<(), ApiErrorPayload>`

- [ ] **Step 1: Write unit tests in `src-tauri/src/cache.rs`, `src-tauri/src/commands.rs` and `src-tauri/src/lib.rs`**

Tests (covering Review Focus #5):
- `clamps_offscreen_disconnected_monitor_coords_to_primary_monitor`: `prefs` at `x = 3000, y = 100` with single `1920x1080` monitor clamps cleanly inside `0..1920, 0..1080`.
- `preserves_valid_second_monitor_coords`: `prefs` at `x = 2000, y = 100` with monitors `[0..1920, 1920..3840]` stays unchanged.
- `recovers_hidden_header_even_with_visible_body` restores a 520×460 window at `(100, -360)` on a 1920×1080 desktop. Although 100 pixels of the body are visible, the restored top must equal the work area's top. Repeat with a top taskbar at `y = 40` and a partially clipped header.
- `restores_mixed_dpi_and_negative_origins` exercises a left-hand display at 150%, an oversized saved window, a disconnected display, a locked widget, and a transient empty monitor list. A second restore must be idempotent.
- `geometry_burst_commits_one_snapshot` uses an injected clock and recording writer. Mix move, resize and scale-change events. After the debounce interval expect one write of the newest physical origin and logical size. At 150% a physical 780×690 client area must restore at 520×460 logical pixels. Minimized or zero-sized events must not replace it.
- `geometry_flush_preserves_lock` toggles the lock during a pending move and closes before the timer expires. Expect the last valid bounds and current lock after restart, with no second write from the old timer. Verify the native resize setting follows lock and unlock.
- `month_cache_roundtrip_writes_and_reads_json` (using `std::env::temp_dir()`).
- `cache_requires_active_session_and_month` covers a restart with the same login while offline, a signed-out launch, a second login in the same month and legacy cache data without an owner. Only the first case can display the seeded events.
- `sign_out_removes_events_and_preserves_prefs` verifies memory, disk and pending temporary files are cleared. A late A result must leave B's cache unchanged. Simulate a deletion error and verify stale data remains inaccessible.
- `late_month_cannot_commit` completes December → January in reverse order and December → January → December with the original December response last. Check disk content and the commit count. Also deliver an old request to Rust after the new request has registered.
- `list_commits_only_complete_month` seeds a known month and simulates a failure on page two. Verify that the old cache survives, then run a successful multi-page fetch and verify one complete cache replacement, including the case of a genuinely empty month.

- [ ] **Step 2: Implement `cache.rs`, `win_desktop.rs` and `commands.rs` and extend `lib.rs`**

**Session and cache lifecycle**

1. Rust owns the active grant, pending login attempt, latest view and request counter. At startup restore auth first. Render an empty shell until the login is known. The display cache is a single file containing `{ schemaVersion: 2, sessionId, monthKey, events }`. Keep the request counter in memory. Read only when the session matches the active stored login, the month matches and the schema is current. A different month is a cache miss. Remove old-schema, unowned or retired-session data under the shared lock. Use a fixed application path and keep OAuth values out of the file.
2. On sign-out, account switch, explicit re-login, validated client replacement, or confirmed auth expiry, retire the current session and request before cleanup. Invalidate pending login attempts and clear in-memory events, token entries and the event cache, including temporary files and old monthly files. Retain geometry, lock state and client settings unless explicitly reset. On a malformed import, change nothing.
3. Notify the frontend of retirement immediately via `widget://auth-changed` with the retired session ID and resulting status. A failed deletion must remain a cache miss. Report the cleanup error, retry removal and never expose old data to a new login. Activate a login candidate only if its attempt is still current and prior data is isolated. Give each interactive login a fresh identifier, even if the Google account is the same. A normal refresh preserves the identifier. A transient network error allows read-only data for the same login and month.

**Request ordering and cache writes**

- Both reads register the same immutable `(sessionId, monthKey, requestId)` before any asynchronous work. Validate the session against Rust state, reject a lower ID and allow an equal ID only for the identical view. A higher ID becomes current. Bind every page and write to the captured grant. Reject writes from an editor opened in a retired login.
- Await the complete `GcalClient::list_events` result outside the state lock. On success, reacquire the same lock used for retirement, recheck the entire tuple and call `save_cached_month` once only if it is still current. Serialize the check and final file replacement with invalidation. Atomically replace the file using a temporary file in the same directory. Never hold a state lock across HTTP.
- Recheck cached reads before returning. Superseded results and errors cannot replace current data. A successful mutation invalidates any in-flight pre-write result for that session, clears the outdated month snapshot and triggers a fresh request for the currently selected month. Keep the request counter increasing when invalidating a view.

**Visible header and window recovery**

1. On startup, tray restore, display attachment or removal, and DPI or work-area changes, enumerate [Tauri monitor work areas and scales](https://docs.rs/tauri/latest/tauri/window/struct.Monitor.html). Convert logical sizes using each candidate's scale. Keep a fully contained window unchanged. Otherwise choose the work area with the largest physical intersection, preferring the primary on ties. If there is no overlap, place the window at the primary work area's top right.
2. Clamp the desired logical size to the 380×340 minimum when it fits and to the available maximum. Convert to physical size at the chosen scale. Use signed wide arithmetic, including on displays left of the primary. Clamp `x` to `[left, right - width]` and `y` to `[top, bottom - height]`. This places the entire header, including its drag surface and controls, inside one work area. Never rely on the number of visible body pixels.
3. If a work area is smaller than the normal minimum, temporarily lower that minimum and allow calendar scrolling. Restore the normal minimum on a larger display. If no area is available, retry on the next display notification without persisting bad bounds. Apply recovery even while locked, preserve the lock and ignore transient minimized coordinates. Persist only the settled geometry. Reuse `app.default_window_icon()` for the tray and report a missing icon during setup.

**One owner for geometry and lock state**

- Register one `main.on_window_event` listener in `lib.rs` for the `main` window. Route `WindowEvent::Moved`, `WindowEvent::Resized` and `WindowEvent::ScaleFactorChanged` to the same trailing 200 ms debounce. Ignore minimized, zero-sized and intermediate restore events. After programmatic recovery, feed the final bounds through this same path. [Tauri window events](https://docs.rs/tauri/latest/tauri/enum.WindowEvent.html)
- At the end of the burst, read `outer_position()` in physical pixels, `inner_size()` and `scale_factor()` together. Convert the inner size to logical pixels once. Merge the current lock flag, skip unchanged snapshots and write through `cache::save_window_prefs`. Cancel superseded timers and flush any pending valid snapshot once on close or tray exit before the window is destroyed. Do not expose a geometry-write IPC command or save geometry from TypeScript.
- Have `set_window_locked` and the tray toggle use the same Rust state and writer. Apply `main.set_resizable(!locked)` on startup and lock changes. Persist the flag without overwriting pending geometry, then emit `widget://lock-changed`. Keep programmatic recovery available while locked. The frontend updates drag regions and handles only after confirmed lock changes. [Tauri window controls](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindow.html#method.set_resizable)

In `lib.rs`, register plugins (`tauri_plugin_dialog`, `tauri_plugin_opener`, `tauri_plugin_autostart`), build the system tray menu (`표시/복구`, `위치 잠금`, `지금 새로고침`, `Windows 시작 시 자동 실행`, `인증 재설정`, `종료`) and connect `widget://refresh`, `widget://lock-changed`, `widget://open-setup` and `widget://auth-changed` to the frontend.

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/cache.rs src-tauri/src/win_desktop.rs src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "feat: add cache, Win32 Acrylic desktop layer, tray menu, and IPC commands"
```

---

### Task 7: Frontend Calendar UI, In-Window CRUD Modal, OAuth Setup & 5-Min Sync

**Files:**
- Create: `src/api/bridge.ts`
- Create: `src/api/syncState.ts`
- Create: `src/ui/monthView.ts`
- Create: `src/ui/eventModal.ts`
- Create: `src/ui/setupModal.ts`
- Create: `src/ui/resize.ts`
- Create: `src/styles.css`
- Create: `src/main.ts`
- Modify: `index.html`
- Test: `tests/syncState.test.ts`
- Test: `tests/resize.test.ts`

**Interfaces:**
- Consumes: Task 1–3 modules (`types/calendar.ts`, `calendar/grid.ts`, `calendar/spanning.ts`, `calendar/eventForm.ts`) and Task 6 IPC command names.
- Produces: Complete single-window interactive Korean UI running inside WebView2 (and previewable via Vite in a browser with graceful non-Tauri fallback error messaging).

- [ ] **Step 1: Write failing tests for sync state and frameless resizing**

Verify:
- `formatLocalTzOffset(new Date(...))` formats `+09:00` (KST) / `-05:00` correctly.
- Import `tests/fixtures/ipc.json` from Task 1. Its signed-in example enables the calendar and its `expiredError` maps to `{ text: '로그인이 만료되었습니다 (7일 테스트 제한 또는 권한 취소).', actionLabel: '다시 로그인' }`. Verify `rate_limited` reaches the request-limit banner.
- Error payload `{ kind: 'offline' }` keeps only matching session and month data visible, marked read-only.
- Use controlled promises for December → January, December → January → December and account A → B on the same month. Complete old successes, errors and finalizers last. Verify the visible month, event list, banner, spinner and open modal always belong to the active view.
- Finish the live request before the cache read. A later cache hit must leave even an empty live result intact. Start a month load while the timer is busy and save an event before it completes. Confirm the post-save fetch runs and a pre-save response cannot overwrite it.
- Sign out while an editor and day list are open. Before awaiting IPC, the screen must contain no old event text, memo or draft. A late login callback, refresh, list or mutation from the retired account must have no effect.
- In `tests/resize.test.ts` mock the window API. Each edge or corner must start exactly one native resize with its matching direction. Locked, non-primary and non-left-button input, an open modal and ordinary calendar controls must produce no resize. Unlocking must restore behavior without duplicate handlers.

- [ ] **Step 2: Run test to verify it fails**

Run: `npm test`
Expected: FAIL (the bridge, sync controller and resize module are missing).

- [ ] **Step 3: Implement the bridge, `src/api/syncState.ts`, views, modals, styling and startup**

**Coordinate every read from one controller**

Initialize from `get_auth_status()` and seed the counter from `lastRequestId`. On each navigation, manual refresh, timer refresh or completed write, capture a fresh `ViewRequest` with `++requestId`. Use that same snapshot for cache and live reads. Navigation must start immediately even if the previous month is loading. Coalesce only duplicate timer ticks for an already loading view. Never drop the refresh requested after a successful write.

```ts
export function isCurrentView(current: ViewRequest | null, incoming: ViewRequest): boolean {
  return current !== null &&
    current.sessionId === incoming.sessionId &&
    current.monthKey === incoming.monthKey &&
    current.requestId === incoming.requestId;
}
```

- Check `isCurrentView` after each await and before changing events, selection, banners or loading state, including in `catch` and `finally`. For each request, keep `liveApplied` false until a complete live response arrives. Set it even for an empty list. Ignore cached data after that point. Clear a previous month's event rows immediately on navigation. A matching offline cache remains readable.
- Invalidate the active view before dispatching a write, then refresh the current selection on success. On write failure restore the current editor draft and end the busy state only if that editor is still open in the same login. Report a follow-up refresh failure separately from a successful write. A write from an old session cannot trigger a read under the new login.
- On local sign-out or switch, synchronously clear the active view, rows, selection, day list, modal contents, drafts and pending timer callbacks before awaiting IPC. Apply the same reset for backend retirement via `widget://auth-changed` only when the retired ID matches the current login. Ignore stale auth callbacks by checking the current auth operation. Restart reads only after confirming a signed-in state with a session ID.

**Frameless resize handles**

In `src/ui/resize.ts` bind four edge strips and four corner handles once. Use the Tauri [startResizeDragging API](https://v2.tauri.app/reference/javascript/api/namespacewindow/#startresizedragging) for native resizing. Keep resize handles separate from `data-tauri-drag-region`. Use the following pointer handler on each dedicated handle.

```ts
import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';

export const directions = [
  'North', 'NorthEast', 'East', 'SouthEast',
  'South', 'SouthWest', 'West', 'NorthWest'
] as const;

export async function beginResize(
  event: PointerEvent,
  direction: (typeof directions)[number],
  locked: boolean,
  modalOpen: boolean
): Promise<void> {
  if (locked || modalOpen || !event.isPrimary || event.button !== 0 || !isTauri()) return;
  event.preventDefault();
  event.stopPropagation();
  await getCurrentWindow().startResizeDragging(direction);
}
```

- On `pointerdown` read the current lock and modal state and call `beginResize`. Handle a rejected promise with a Korean status message. Use the native resize operation only. No parallel Win32 hit-test handler or pointer-move sizing loop is needed.
- Place narrow transparent hit areas along the outside of the content, with corners taking priority and the appropriate directional cursors. Keep them clear of buttons, scrollbars, event bars and day cells. Count any reserved padding when measuring the calendar. Disable handle hit testing while locked, during modal interaction and before initial preferences load.
- On lock remove `data-tauri-drag-region` from the header and disable the handles. On unlock restore the attribute to the free header area only and reactivate the same handles. ResizeObserver updates the layout without writing preferences.

**Calendar interactions**

- Header bar: draggable region, `◀`, `YYYY년 M월`, `▶`, `오늘`, `↻` (새로고침), lock indicator, and `+` button.
- Inline status banner directly under header for `auth_expired` (one-click `다시 로그인` button), `offline`, and `rate_limited`.
- Week rows use seven `minmax(0, 1fr)` columns. Place the date and the clickable `+N` badge side by side in a reserved line above the bars. The badge opens the full day list. Keep event titles on one line with ellipsis and provide an accessible full label. Clicking an empty date adds an event on that date.
- Size the calendar from remaining space after the header, banner and weekday labels. Use [ResizeObserver](https://developer.mozilla.org/en-US/docs/Web/API/ResizeObserver) on the available grid area. Remeasure when the banner, week count, font metrics or scale changes. In one animation frame call `laneCapacity` using the smallest actual row height, the reserved line plus padding, and bar height plus gap. Pass the result to `layoutWeekEvents(weekDays, events, maxLanes)` and recalculate `+N` from all events. Ignore unchanged measurements.
- A 340-pixel window with 36 pixels for the header, 32 for a banner and 20 for weekdays leaves 252 pixels, or 42 per week in a six-week month. With 22 reserved and 16 per bar, one bar fits and four events show `+3`. If zero bars fit, the badge counts every event. If even the reserved line cannot fit, scroll the grid vertically and keep the header visible. Adapt measurements to the actual Korean text.
- In-window `eventModal.ts` (`<dialog>`) includes Title, Start Date, End Date, All-day, Start/End Time with seconds, Memo, Save, Cancel and Delete. Preserve unedited fractional seconds outside the time control. Keep the original event snapshot and call `buildEventPatch` on edits. Constrain the dialog to the viewport and scroll its body. If `event.isRecurringInstance === true`, display `반복 일정의 이 날짜만 수정됩니다` and the `Google 캘린더에서 전체 수정` link using `opener`.
- In-window `setupModal.ts`: File picker button (`client_secret.json 불러오기`) + collapsible manual Client ID / Secret inputs + `Google 계정으로 로그인` button.
- `main.ts` starts a single five-minute timer after sign-in. Route timer, manual, navigation, post-write and tray refreshes through the same controller. Stop the timer on retirement. Listen for `widget://refresh`, `widget://lock-changed`, `widget://open-setup` and `widget://auth-changed`.

- [ ] **Step 4: Run frontend tests and production build on Linux**

Run: `npm test && npm run build`
Expected: PASS (all Vitest suites pass and `tsc --noEmit && vite build` succeeds with 0 errors).

- [ ] **Step 5: Commit**

```bash
git add index.html src/ tests/syncState.test.ts tests/resize.test.ts
git commit -m "feat: implement Acrylic monthly calendar UI, CRUD modal, OAuth setup, and sync loop"
```

---

### Task 8: GitHub Actions Windows Build Workflow & Korean Setup Documentation

**Files:**
- Create: `.github/workflows/windows-build.yml`
- Create: `README.md`

**Interfaces:**
- Produces: Reproducible Windows `.exe`/installer build pipeline on `windows-latest` and complete Korean user setup guide.

- [ ] **Step 1: Create `.github/workflows/windows-build.yml`**

Trigger on `push` to `main` and `workflow_dispatch`. Use `windows-latest` with checkout, Node 20, Rust stable (`dtolnay/rust-toolchain@stable`) and Cargo caching. Run the following steps from the repository root. Task 1 enables `bundle.active`, selects `nsis` and runs `npm run build` through `beforeBuildCommand`. The local CLI uses the checked-in npm lockfile.

```yaml
- name: Verify required application icons
  shell: pwsh
  run: |
    foreach ($file in @('src-tauri/icons/icon.ico', 'src-tauri/icons/icon.png')) {
      if (!(Test-Path -LiteralPath $file -PathType Leaf) -or (Get-Item -LiteralPath $file).Length -eq 0) {
        throw "Required icon missing or empty: $file"
      }
    }
- run: npm ci
- run: npm test
- run: cargo build --manifest-path src-tauri/Cargo.toml --lib --bin gcal-desktop-widget
- run: cargo test --manifest-path src-tauri/Cargo.toml
- run: npm run tauri -- build
- name: Verify both Windows binaries
  shell: pwsh
  run: |
    $release = 'src-tauri/target/release'
    $app = Get-Item -LiteralPath "$release/gcal-desktop-widget.exe" -ErrorAction Stop
    $installers = @(Get-ChildItem -LiteralPath "$release/bundle/nsis" -Filter '*.exe' -File -ErrorAction Stop)
    if ($app.Length -eq 0 -or $installers.Count -eq 0 -or ($installers | Where-Object { $_.Length -eq 0 })) {
      throw 'The application or NSIS installer is missing or empty.'
    }
- name: Upload NSIS installer
  uses: actions/upload-artifact@v7
  with:
    name: windows-installer
    path: src-tauri/target/release/bundle/nsis/*.exe
    if-no-files-found: error
- name: Upload application executable
  uses: actions/upload-artifact@v7
  with:
    name: windows-exe
    path: src-tauri/target/release/gcal-desktop-widget.exe
    if-no-files-found: error
```

Keep the [artifact uploads](https://github.com/actions/upload-artifact#customization-if-no-files-are-found) separate so one existing executable cannot hide a missing installer. Verify the first Windows run produces both downloads. Install the NSIS build on a clean Windows test account, launch the app and check the selected icon in Explorer and the system tray.

**Windows acceptance checks after the build**

- [ ] Confirm the MSVC debug build links both targets with no output-name collision. Confirm the release artifact remains `gcal-desktop-widget.exe` and the NSIS installer starts it.
- [ ] Resize from all four edges and corners, move using the free header, then lock. Verify both gestures stop while calendar controls still work. Unlock, resize, close immediately and restart. Verify the latest bounds and lock state survive without a second geometry write.
- [ ] Open August 2026 at 380×340 with six weeks, a Korean status banner and four overlapping events. At 100% and 150% scaling, verify the date, visible bars and `+N` do not overlap. Open every event via the day list. Hide the banner, enlarge the window and verify the count adjusts.
- [ ] Move the widget to a scaled secondary monitor, disconnect it, use `Win + D` and restore from the tray. Repeat while locked. The entire header must be visible and usable after unlocking.
- [ ] With test data, change accounts during a delayed fetch and restart offline. Verify no event from the old account appears. Change only the title of an event ending at `00:00:30`, reload it, and confirm both the second day and original seconds remain.

- [ ] **Step 2: Write concise Korean `README.md`**

Cover:
1. Google Cloud Console에서 무료 **데스크톱 앱(Desktop app)** OAuth 클라이언트 생성 및 `client_secret.json` 다운로드 방법.
2. 7일 토큰 만료를 없애는 **프로덕션(In Production)** 전환 방법 (본인 계정 사용 시 "확인되지 않은 앱" → *고급 → 계속* 안내).
3. GitHub Actions에서 설치용 `windows-installer`와 단독 실행용 `windows-exe`를 구분해 안내한다. Windows 로컬 빌드는 Rust와 Visual Studio Build Tools를 설치한 뒤 프로젝트 루트에서 `npm ci`와 `npm run tauri -- build`를 차례로 실행한다. 설치 파일은 `src-tauri/target/release/bundle/nsis/`에 생성된다.
4. `Win + D` 사용 후 트레이에서 복구하는 방법, 제목 표시줄로 이동하는 방법, 가장자리와 모서리로 크기를 조절하는 방법을 설명한다. 위치 잠금을 켜면 이동과 크기 조절이 함께 잠긴다.

- [ ] **Step 3: Run final local verification & commit**

Run: `npm test && npm run build && git status`
Expected: All tests pass, clean build, working tree clean after commit.

```bash
git add .github/workflows/windows-build.yml README.md
git commit -m "ci: add Windows Tauri build workflow and Korean setup guide"
```
