# In-App Self-Updater Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Enable one-click in-app updates for Windows NSIS installations using Tauri v2's `tauri-plugin-updater` and signed GitHub Releases (`latest.json`).

**Architecture:** Rust mediates all update HTTP traffic, signature verification, download progress, window-state flush, and NSIS installation via `src-tauri/src/updater.rs` and two Tauri commands (`check_update`, `install_update`), keeping zero new npm dependencies or webview updater capabilities. The TypeScript UI adds silent startup checking, a manual system-tray check, progress display, and low-priority banner notifications, while a new `.github/workflows/release.yml` publishes signed releases without requiring secrets in normal branch CI.

**Tech Stack:** Tauri v2 (`tauri-plugin-updater = "2"`), Rust 2021 (`tokio`, `serde`), TypeScript 5.6, Vitest 2 + jsdom, GitHub Actions (`tauri-apps/tauri-action`).

**Spec:** `docs/superpowers/specs/2026-12-13-in-app-updater-design.md`

## Global Constraints

- **No new npm packages or webview updater capabilities:** Keep `package.json` runtime dependencies and `src-tauri/capabilities/default.json` unchanged; mediate all updater actions through Rust commands.
- **Keep CSP intact:** All update HTTP requests run in Rust via `tauri-plugin-updater`, never from the webview.
- **No private keys in repo or chat:** User generates the Ed25519 keypair locally (`npx tauri signer generate`), saves `TAURI_SIGNING_PRIVATE_KEY` in GitHub Secrets, and supplies only `pubkey` for `src-tauri/tauri.conf.json`. Task 2 gates final `pubkey` insertion on user-provided key (using an explicit empty `""` guard until provided).
- **Keep `windows-build.yml` secret-free:** Default `bundle.createUpdaterArtifacts` in `src-tauri/tauri.conf.json` stays `false`; only `src-tauri/tauri.release.conf.json` enables `true`.
- **CI `Cargo.lock` bootstrap:** Adding `tauri-plugin-updater = "2"` requires generating `src-tauri/Cargo.lock` on Windows CI once before enforcing `cargo build --locked` / `cargo test --locked`.
- **Preserve all user state across updates:** Flush window preferences (`desktop::flush`) between `update.download()` and `update.install(bytes)`. Never interrupt an active event save (`dialog.dataset.saving`) or OAuth login (`pending`).

## Review Focus

- **Empty/placeholder `pubkey` guard:** If `tauri.conf.json` has an empty `pubkey` (e.g., before user supplies their key or on a fork build), `check_update` must return a clean `ApiErrorPayload` instead of panicking or attempting unsigned updates.
- **Concurrent check/install race:** Rapidly clicking tray **업데이트 확인** twice, or clicking **업데이트** while a check/download is already running, must not spawn parallel downloads or drop the cached `Update` handle.
- **Install guard during active work:** Clicking **업데이트** (or receiving a tray check) while an event save (`dialog.dataset.saving`) or OAuth login (`pending`) is active must not exit the app or clobber the active flow.
- **Download/signature error recovery:** If `update.download(...)` fails (network drop or signature mismatch), the app must stay running, re-enable normal UI controls, keep the cached update retryable or cleanly reset `updating = false`, and show a dismissible Korean error message.
- **Banner priority & signed-out/offline startup:** Startup auto-check failing offline must never display an error banner; an available update banner must yield to `pending` login, active `notice`, and `sync.issue` (`auth_expired`, `offline`, `rate_limited`, `invalid_credentials`), and appear once those clear.

---

### Task 1: Shared IPC update types & pure Rust updater state/progress logic

**Files:**
- Modify: `src-tauri/src/models.rs`
- Modify: `src/types/calendar.ts`
- Modify: `tests/fixtures/ipc.json`
- Modify: `tests/smoke.test.ts`
- Create: `src-tauri/src/updater.rs`
- Modify: `src-tauri/src/lib.rs` (declare `pub mod updater;`)

**Interfaces:**
- Produces:
  - Rust structs (`src-tauri/src/models.rs`):
    - `UpdateInfo { pub version: String, pub current_version: String, pub notes: Option<String> }` (`#[serde(rename_all = "camelCase")]`)
    - `UpdateProgress { pub downloaded: u64, pub total: Option<u64>, pub percent: Option<u8> }` (`#[serde(rename_all = "camelCase")]`)
  - TS interfaces (`src/types/calendar.ts`):
    - `UpdateInfo { version: string; currentVersion: string; notes?: string }`
    - `UpdateProgress { downloaded: number; total?: number; percent?: number }`
  - Rust pure helpers (`src-tauri/src/updater.rs`):
    - `pub fn is_configured_pubkey(pubkey: &str) -> bool`
    - `pub struct ProgressTracker` with `pub fn new() -> Self`, `pub fn advance(&mut self, chunk: usize, total: Option<u64>) -> Option<UpdateProgress>` (emits on 0%, >=2% step, or 100%, or every >=256 KB when `total` is `None`; clamps `percent` to `0..=100`).

- [ ] **Step 1: Add failing IPC contract assertions for `UpdateInfo` and `UpdateProgress` in `tests/fixtures/ipc.json` and `tests/smoke.test.ts`**

Add `updateInfo` and `updateProgress` fixtures to `tests/fixtures/ipc.json` and assert their TypeScript types and optional-field omission in `tests/smoke.test.ts`.

- [ ] **Step 2: Run `npx vitest run tests/smoke.test.ts --reporter=basic` to verify failure**
  - Expected: FAIL (TypeScript/Vitest missing `UpdateInfo` / `UpdateProgress` or property mismatch).

- [ ] **Step 3: Add `UpdateInfo` and `UpdateProgress` to `src/types/calendar.ts` and `src-tauri/src/models.rs` (plus `shared_contract` assertions in `models.rs::tests`)**

- [ ] **Step 4: Run `npx vitest run tests/smoke.test.ts --reporter=basic` and `npx tsc --noEmit`**
  - Expected: PASS (`1 passed`), `tsc` exit 0.

- [ ] **Step 5: Create `src-tauri/src/updater.rs` with `is_configured_pubkey`, `ProgressTracker`, and Rust unit tests (`progress_throttles_and_clamps`, `pubkey_rejects_empty_or_whitespace`)**
  - Register `pub mod updater;` in `src-tauri/src/lib.rs`.

- [ ] **Step 6: Commit**
  - `git commit -m "feat(updater): add shared update IPC types and progress tracker"`

---

### Task 2: Wire `tauri-plugin-updater`, Rust commands (`check_update`, `install_update`), tray menu, and config files

**Files:**
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/tauri.conf.json`
- Create: `src-tauri/tauri.release.conf.json`
- Modify: `src-tauri/src/updater.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `UpdateInfo`, `UpdateProgress`, `ApiResult`, `ApiErrorPayload` (`models.rs`); `is_configured_pubkey`, `ProgressTracker` (`updater.rs`); `win_desktop::flush` (`win_desktop.rs`).
- Produces:
  - Tauri commands:
    - `check_update(app: tauri::AppHandle, state: State<'_, Backend>) -> ApiResult<Option<UpdateInfo>>`
    - `install_update(window: WebviewWindow, state: State<'_, Backend>) -> ApiResult<()>`
  - Tauri events emitted to webview:
    - `"widget://check-update"` (payload `()`) when tray menu **업데이트 확인** is clicked
    - `"widget://update-progress"` (payload `UpdateProgress`) during `install_update` download

- [ ] **Step 1: Add `tauri-plugin-updater = "2"` to `src-tauri/Cargo.toml`**

- [ ] **Step 2: Configure `plugins.updater` in `src-tauri/tauri.conf.json` and create `src-tauri/tauri.release.conf.json`**
  - In `src-tauri/tauri.conf.json`:
    - Under `bundle`: `"createUpdaterArtifacts": false`
    - Under `plugins.updater`:
      - `"endpoints": ["https://github.com/Leeeecw/gcal-desktop-widget/releases/latest/download/latest.json"]`
      - `"pubkey": "<USER_SUPPLIED_PUBKEY_OR_EMPTY_UNTIL_PROVIDED>"`
      - `"windows": { "installMode": "passive" }`
  - In `src-tauri/tauri.release.conf.json`:
    - `{"bundle": {"createUpdaterArtifacts": true}}`

- [ ] **Step 3: Implement `UpdateManager` in `src-tauri/src/updater.rs`**
  - Holds `busy: tokio::sync::Mutex<()>` (or `AtomicBool` try-lock guard so concurrent check/install fails fast with `ApiErrorPayload::api("업데이트를 처리하는 중입니다.")`) and `pending: std::sync::Mutex<Option<tauri_plugin_updater::Update>>`.
  - `check(&self, app: &tauri::AppHandle) -> ApiResult<Option<UpdateInfo>>`:
    - Guard on `is_configured_pubkey` (read configured `pubkey` from `app.config().plugins.0.get("updater")` or pass constant) — return `ApiErrorPayload::api("업데이트 서명 키가 설정되지 않았습니다.")` if empty.
    - Call `app.updater()?.check().await` mapping network errors to `ApiErrorPayload::offline()` and other errors to `ApiErrorPayload::api("업데이트를 확인할 수 없습니다.")`.
    - Store `Some(update)` in `self.pending` and return `Ok(Some(UpdateInfo { version, current_version, notes }))`, or clear `self.pending` and return `Ok(None)`.
  - `install(&self, window: &tauri::WebviewWindow) -> ApiResult<()>`:
    - Take `pending` update (returning `ApiErrorPayload::api("설치할 업데이트가 없습니다. 다시 확인해 주세요.")` if `None`).
    - Call `let bytes = update.download(|chunk, total| { ... emit widget://update-progress ... }, || { ... }).await`; on error, restore `update` back into `self.pending` so retry works and return mapped `ApiErrorPayload`.
    - Call `crate::win_desktop::flush(window);` before `update.install(bytes)` so window geometry/lock state is persisted prior to NSIS exit/relaunch.
  - Add Rust unit test `busy_guard_rejects_concurrent_update_ops` verifying single-flight rejection.

- [ ] **Step 4: Register plugin, `Backend.updater`, commands, and tray menu item in `src-tauri/src/commands.rs` and `src-tauri/src/lib.rs`**
  - Register `.plugin(tauri_plugin_updater::Builder::new().build())` in `lib.rs`.
  - Add `pub updater: crate::updater::UpdateManager` to `Backend`.
  - Add `check_update` and `install_update` commands in `commands.rs` and `generate_handler![]` in `lib.rs`.
  - Add tray menu item `let update = item("update", "업데이트 확인")?;` between `refresh` and `autostart`; on click, call `desktop::reveal(&w, false)` and `let _ = w.emit("widget://check-update", ());`.

- [ ] **Step 5: Verify `src-tauri/tauri.conf.json` and `src-tauri/tauri.release.conf.json` are valid JSON**
  - Run: `python3 -c 'import json; json.load(open("src-tauri/tauri.conf.json")); json.load(open("src-tauri/tauri.release.conf.json"))'`
  - Expected: exit 0.

- [ ] **Step 6: Commit**
  - `git commit -m "feat(updater): wire tauri-plugin-updater, Rust IPC commands, and tray menu"`

---

### Task 3: Frontend update bridge, banner UX, progress display, and TDD tests

**Files:**
- Modify: `src/api/bridge.ts`
- Modify: `src/main.ts`
- Modify: `tests/dialogs.test.ts`

**Interfaces:**
- Consumes: `check_update`, `install_update` Tauri commands; `widget://check-update`, `widget://update-progress` events; `UpdateInfo`, `UpdateProgress` (`src/types/calendar.ts`).
- Produces: `api.checkUpdate(): Promise<UpdateInfo | null>`, `api.installUpdate(): Promise<void>`.

- [ ] **Step 1: Write failing frontend tests in `tests/dialogs.test.ts`**
  - Add `checkUpdate: vi.fn()`, `installUpdate: vi.fn()` to hoisted `bridge` mock (default `bridge.checkUpdate.mockResolvedValue(null)` in `beforeEach`).
  - Add tests:
    1. `silently ignores startup update check failure without showing an error banner` — `bridge.checkUpdate.mockRejectedValue(offline)`, boot signed in, assert `aside` stays hidden.
    2. `shows update banner below higher-priority errors and installs with progress on click` — `bridge.checkUpdate.mockResolvedValue({ version: '0.2.0', currentVersion: '0.1.2' })`, verify banner shows `v0.2.0` + `업데이트` button; when `offline` issue is active, offline banner wins; once live refresh clears issue, update banner appears; clicking `#action` invokes `bridge.installUpdate`, receiving `update-progress` (`{ downloaded: 50, total: 100, percent: 50 }`) renders `50%` and hides/disables action button.
    3. `reports latest version and errors on manual tray check` — emit `check-update` when `bridge.checkUpdate` resolves `null` → shows dismissible `'최신 버전'` notice; when `bridge.checkUpdate` rejects → shows dismissible error notice.
    4. `blocks update installation while an event save is pending and recovers on install failure` — while `dialog.dataset.saving` is set, clicking update does not invoke `bridge.installUpdate`; after saving ends, if `bridge.installUpdate` rejects, `updating` resets and a dismissible error notice appears.

- [ ] **Step 2: Run `npx vitest run tests/dialogs.test.ts --reporter=basic` to verify all 4 new tests FAIL**
  - Expected: FAIL (`bridge.checkUpdate` never called / banner missing).

- [ ] **Step 3: Implement `api.checkUpdate` / `api.installUpdate` in `src/api/bridge.ts` and update state/banner/event handling in `src/main.ts`**
  - Track `availableUpdate: UpdateInfo | null = null`, `updating = false`, `updateProgress: UpdateProgress | null = null`, `checkingUpdate = false`.
  - Banner priority in `render()`:
    1. `!native`
    2. `pending` (OAuth login)
    3. `updating` (`업데이트 다운로드 중...` + optional ` N%`, no clickable action button)
    4. `notice`
    5. `hint` (`sync.issue`)
    6. `availableUpdate` (`새 버전 v${availableUpdate.version} 사용 가능`, button `업데이트` → `runUpdate()`)
    7. `started && !signed`
  - `checkForUpdate(manual: boolean)`: skip if `!native || updating || checkingUpdate`; set `checkingUpdate = true`; on result `info`, set `availableUpdate = info` (and clear stale notice on manual check); on `null`, set `availableUpdate = null` and if `manual` call `warn('최신 버전을 사용 중입니다.')`; on error, if `manual` call `warn(asError(e).message)`.
  - `runUpdate()`: guard `if (!native || !availableUpdate || updating || pending || dialog.dataset.saving) return`; set `updating = true`, `updateProgress = null`, `render()`; call `await api.installUpdate()`; in `catch (e)` set `updating = false`, `updateProgress = null`, `warn(asError(e).message)`.
  - Register `on('check-update', () => void checkForUpdate(true))` and `on<UpdateProgress>('update-progress', (p) => { if (updating) { updateProgress = p; render() } })` in `boot()`, and trigger `void checkForUpdate(false)` at the end of `boot()`.

- [ ] **Step 4: Run `npx vitest run --reporter=basic` and `npm run build`**
  - Expected: all tests PASS (45/45), `tsc --noEmit` + `vite build` exit 0.

- [ ] **Step 5: Commit**
  - `git commit -m "feat(ui): add background/manual update check banner and progress UI"`

---

### Task 4: Signed GitHub Releases workflow, `Cargo.lock` bootstrap, and README documentation

**Files:**
- Create: `.github/workflows/release.yml`
- Modify: `.github/workflows/windows-build.yml` (1-time `Cargo.lock` bootstrap step, then restored to `--locked`)
- Modify: `README.md`

- [ ] **Step 1: Create `.github/workflows/release.yml`**
  - Triggers: `push: tags: ['v*']` and `workflow_dispatch` with input `publish` (`type: boolean`, `default: false`).
  - Permissions: `contents: write`.
  - Steps on `windows-latest`:
    1. Checkout, setup Node 20, Rust stable, rust-cache.
    2. Validate `TAURI_SIGNING_PRIVATE_KEY` secret is non-empty and `plugins.updater.pubkey` in `src-tauri/tauri.conf.json` is non-empty.
    3. Validate SemVer parity across `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json` (and on `push` tag event, validate `v<version> == github.ref_name`).
    4. Run `npm ci`, `npm test`, `npm run build`, `cargo test --locked --manifest-path src-tauri/Cargo.toml`.
    5. Run `tauri-apps/tauri-action@v0` with `GITHUB_TOKEN`, `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, `args: --config src-tauri/tauri.release.conf.json`, `tagName: v__VERSION__`, `releaseName: 'GCal Desktop Widget v__VERSION__'`, `releaseDraft: ${{ github.event_name == 'workflow_dispatch' && !inputs.publish }}`, `prerelease: false`.
    6. Keep existing icon check and NSIS payload sanity checks.

- [ ] **Step 2: Update `README.md`**
  - Document in-app update behavior (NSIS installed edition auto-check + tray **업데이트 확인**).
  - Document one-time Ed25519 key setup (`npx tauri signer generate`, `TAURI_SIGNING_PRIVATE_KEY` GitHub Secret, `pubkey` in `tauri.conf.json`) and how to publish a new release (`package.json`/`Cargo.toml`/`tauri.conf.json` version bump + `git tag vX.Y.Z && git push origin vX.Y.Z`).

- [ ] **Step 3: Bootstrap `src-tauri/Cargo.lock` via Windows CI**
  - Gate: Before merging to `feat/windows-gcal-widget`, run a one-time branch CI workflow on `windows-latest` to generate `src-tauri/Cargo.lock` with `tauri-plugin-updater = "2"`, download & commit the updated `Cargo.lock`, insert the user's `pubkey` in `src-tauri/tauri.conf.json`, and verify `windows-build.yml` passes with `cargo build --locked` and `cargo test --locked`.

- [ ] **Step 4: Validate YAML syntax and full frontend test/build**
  - Run: `python3 -c 'import yaml; yaml.safe_load(open(".github/workflows/release.yml"))'` (or JSON/syntax check) and `npx vitest run --reporter=basic && npm run build`.
  - Expected: exit 0, all tests pass.

- [ ] **Step 5: Commit**
  - `git commit -m "ci(release): add signed GitHub Releases workflow and updater docs"`
