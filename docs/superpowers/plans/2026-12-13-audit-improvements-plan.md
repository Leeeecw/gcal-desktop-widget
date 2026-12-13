# Audit Improvements Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fix all verified bugs, security/permission over-exposure, missing tests, and dead code surfaced by the `/ponytail-audit` of `gcal-desktop-widget` with minimal, idiomatic diffs.

**Architecture:** Changes split cleanly into two independent layers: Rust backend fixes (`gcal.rs`, `session.rs`, `oauth.rs`, `commands.rs`, `lib.rs`, `models.rs`, `capabilities/default.json`, `Cargo.toml`) and TypeScript/HTML frontend fixes (`main.ts`, `monthView.ts`, `setupModal.ts`, `syncState.ts`, `types/calendar.ts`, `index.html`), preserving all existing IPC contracts and file formats.

**Tech Stack:** Tauri v2, Rust 2021 (`tokio`, `reqwest`, `serde_json`, `chrono`, `mockito`), TypeScript 5.6, Vite 5, Vitest 2 + jsdom.

**Spec:** Prior `/ponytail-audit` report (14 findings across Must fix, Should fix, and Nice to have).

## Global Constraints

- Preserve Tauri IPC command names and JSON camelCase/snake_case contract checked by `tests/fixtures/ipc.json` (`src-tauri/src/models.rs::tests::shared_contract` and `tests/smoke.test.ts`).
- Keep `src-tauri/icons/icon.ico` and `src-tauri/icons/icon.png` untouched in source control (required by `.github/workflows/windows-build.yml`).
- Never break `cargo build --locked` / `cargo test --locked` on Windows CI (`src-tauri/Cargo.lock` must stay consistent with `src-tauri/Cargo.toml`).
- Follow Ponytail rules: smallest complete change, no speculative abstractions, no new dependencies.
- Because `cargo`/`rustc` is absent in this Linux environment, Rust changes must be statically verified line by line and cannot modify `Cargo.lock` speculatively; TypeScript/HTML changes must follow strict TDD (`RED -> GREEN`) with `npm test` and `npm run build`.

## Review Focus

- `gcal.rs` `POST` (`create_event`) must NOT include `"date": null` or `"dateTime": null` fields — only `PATCH` (`update_event`) clears the opposite field so Google Calendar accepts type toggles.
- `oauth.rs` `callback()` must finish draining request headers under a timeout and drop its `BufReader` borrow before writing the response, without hanging on slow or partial clients.
- `session.rs` `replace_client()` must not alter `AuthStatus` or active login when `save_client_credentials()` fails, and `attempt_tx` must wake any waiting `run_loopback_login` on `invalidate()`.
- `main.ts` banner precedence must still let timed-out OAuth login show `다시 로그인`, route `invalid_credentials` login errors to `설정`, and keep generic signed-out warnings dismissible via `닫기`.
- `monthView.ts` render deduplication must still redraw immediately when `year`, `month`, `todayStr`, or any event field changes, while preserving DOM nodes and keyboard focus when unchanged.

---

### Task 1: Fix Google Calendar `PATCH` all-day ↔ timed conversion (`gcal.rs`)

**Files:**
- Modify: `src-tauri/src/gcal.rs:67-126`, `src-tauri/src/gcal.rs:321-389`

**Interfaces:**
- Consumes: `EventInput`, `EventPatch`, `EventEndpoint` (`src-tauri/src/models.rs`)
- Produces: `model_input_to_google_body(&EventInput) -> ApiResult<Value>` (omits nulls), `model_patch_to_google_body(&EventPatch) -> ApiResult<Value>` (nullifies conflicting `date`/`dateTime`/`timeZone` on `start`/`end`)

- [ ] **Step 1: Add Rust unit tests in `src-tauri/src/gcal.rs` covering `PATCH` vs `POST` type-switch bodies**
  - Add `patch_clears_conflicting_start_end_fields_on_type_switch` asserting:
    - Patching with timed `start`/`end` emits `"date": null` alongside `"dateTime"`.
    - Patching with all-day `start`/`end` emits `"dateTime": null` and `"timeZone": null` alongside `"date"`.
    - `model_input_to_google_body` for both all-day and timed inputs omits `"dateTime"`/`"date"` null keys.
- [ ] **Step 2: Update `boundary` and extract `build_body(e: &EventPatch, patch: bool)` in `src-tauri/src/gcal.rs`**
  - Signature: `fn boundary<T: TimeZone>(e: &EventEndpoint, end: bool, patch: bool, zone: &T) -> ApiResult<Value>`.
  - Update `dst_gap_fold_and_different_offsets` test helper to pass `patch = false`.
- [ ] **Step 3: Commit**
  - `git commit -m "fix(gcal): nullify conflicting start/end fields on PATCH type switch"`

---

### Task 2: Fix `Session::replace_client` ordering, OAuth cancellation, header draining, and Rust auth tests

**Files:**
- Modify: `src-tauri/src/credentials.rs:171-180`
- Modify: `src-tauri/src/session.rs:77-161`, `src-tauri/src/session.rs:303-388`
- Modify: `src-tauri/src/oauth.rs:135-216`, `src-tauri/src/oauth.rs:250-354`
- Modify: `src-tauri/src/commands.rs:17-64`

**Interfaces:**
- Produces:
  - `Session::subscribe_attempt(&self) -> tokio::sync::watch::Receiver<u64>`
  - `oauth::run_loopback_login<F, C>(store: &dyn SecretStore, token_endpoint: &str, open_browser: F, cancel: C) -> ApiResult<OAuthTokens>` where `F: FnOnce(&str) -> Result<(), String>`, `C: std::future::Future<Output = ()>`
  - `commands::read_client_secret_file(path: &std::path::Path) -> ApiResult<OAuthClientCredentials>`

- [ ] **Step 1: Expose `InMemorySecretStore::fail` to crate tests (`pub(crate) fail`) in `src-tauri/src/credentials.rs`**
- [ ] **Step 2: Fix `replace_client` ordering and add `attempt_tx: tokio::sync::watch::Sender<u64>` to `Session` in `src-tauri/src/session.rs`**
  - Call `self.store.save_client_credentials(&c)?` before `self.invalidate(&mut s, AuthStatus::SignedOut, false)?`.
  - Broadcast `s.attempt` via `attempt_tx` inside `invalidate()`, expose `subscribe_attempt(&self)`.
  - Add unit test `failed_client_save_preserves_existing_auth_status` covering failed save from `NeedsCredentials` and `SignedIn`.
- [ ] **Step 3: Drain HTTP headers, add `Content-Length`, return 404 on non-callback paths, and support `cancel` in `src-tauri/src/oauth.rs`**
  - Wire cancellation from `start_oauth_login` in `src-tauri/src/commands.rs` using `attempts.wait_for(|&v| v != n)`.
  - Extract `read_client_secret_file` in `src-tauri/src/commands.rs` and add unit tests for extension, 256 KB size limit, missing file, and valid `.JSON`.
  - Add `loopback_callback_validates_state_cancel_and_exchanges_code` and `loopback_login_stops_when_cancelled` tests in `src-tauri/src/oauth.rs`.
- [ ] **Step 4: Commit**
  - `git commit -m "fix(auth): preserve state on save error, cancel loopback login, drain HTTP headers"`

---

### Task 3: Remove unused permissions, IPC command, `email` field, and unused `windows-sys` features

**Files:**
- Modify: `src-tauri/capabilities/default.json:20-24`
- Modify: `src-tauri/src/commands.rs:135-139`
- Modify: `src-tauri/src/lib.rs:195-198`
- Modify: `src-tauri/src/models.rs:94-96`
- Modify: `src-tauri/src/session.rs:64-66`
- Modify: `src/types/calendar.ts:54-56`
- Modify: `src-tauri/Cargo.toml:38`

**Ruling on Audit #14 (`uuid` direct dependency):** Removing `uuid` from `src-tauri/Cargo.toml` requires regenerating `src-tauri/Cargo.lock` so CI's `cargo build --locked` passes; without `cargo` on this host, hand-editing `Cargo.lock` risks breaking CI if `uuid`'s `v4`/`getrandom` edge changes. Keep `uuid` in `Cargo.toml`/`Cargo.lock` and document the 1-command follow-up for Windows/Rust toolchain users.

- [ ] **Step 1: Delete unused items listed above**
- [ ] **Step 2: Run `npm test && npm run build` to verify TypeScript contract and build**
  - Expected: `8 passed (8)`, `34 passed (34)`, `tsc --noEmit` + `vite build` exit 0.
- [ ] **Step 3: Commit**
  - `git commit -m "chore: remove unused autostart capability, restore_widget command, email field, and win32 features"`

---

### Task 4: Fix signed-out notice banner actions (`src/main.ts`)

**Files:**
- Modify: `src/main.ts:26-78`, `121-174`, `185-188`
- Test: `tests/dialogs.test.ts`

- [ ] **Step 1: Write failing tests in `tests/dialogs.test.ts`**
  - `dismisses generic warnings while signed out instead of looping into login`: emit `warning` while `signed_out`, assert `#action` text is `'닫기'`, click `#action`, assert banner returns to `'Google로 로그인'`.
  - `routes invalid_credentials login failure to the setup dialog`: reject `bridge.login` with `{ kind: 'invalid_credentials', message: '인증 정보를 확인해 주세요.' }`, assert `#action` text is `'설정'`, click `#action`, assert `dialog[open] #forget` is visible.
- [ ] **Step 2: Run `npm test` and verify both new tests FAIL**
  - Expected: FAIL (`expected '다시 로그인' to be '닫기'` and `expected '다시 로그인' to be '설정'`).
- [ ] **Step 3: Implement typed `notice` state (`{ text, kind: 'dismiss' | 'login' | 'setup' } | null`) in `src/main.ts`**
- [ ] **Step 4: Run `npm test` and verify all tests PASS**
  - Expected: all tests pass.
- [ ] **Step 5: Commit**
  - `git commit -m "fix(ui): keep signed-out warnings dismissible and route invalid credentials to setup"`

---

### Task 5: Avoid unnecessary `MonthView` DOM rebuilds & update 'today' at midnight (`src/ui/monthView.ts`, `src/main.ts`)

**Files:**
- Modify: `src/ui/monthView.ts:44-82`
- Modify: `src/main.ts:19-36`, `39-43`, `121-130`, `232-256`
- Test: `tests/dialogs.test.ts`

- [ ] **Step 1: Write failing tests in `tests/dialogs.test.ts`**
  - `preserves calendar cell DOM and keyboard focus when a refresh returns unchanged events`: focus `[data-date="..."]`, click `#refresh` (returning same event list), assert same DOM element reference and `document.activeElement` stays on that cell.
  - `updates the today highlight after midnight even when signed out`: use fake timers starting `2026-12-13T23:59:30` while `signed_out`, assert `2026-12-13` has `.now`, advance timers by 60_000 ms to `2026-12-14T00:00:30`, assert `2026-12-14` has `.now` and `2026-12-13` does not.
- [ ] **Step 2: Run `npm test` and verify both new tests FAIL**
  - Expected: FAIL (focus/DOM element replaced; `.now` stuck on `2026-12-13`).
- [ ] **Step 3: Add `(year, month, todayStr, events)` skip-check in `MonthView.render()` and a 60s date-rollover interval in `src/main.ts`**
- [ ] **Step 4: Run `npm test` and verify all tests PASS**
- [ ] **Step 5: Commit**
  - `git commit -m "fix(calendar): avoid redundant grid rebuilds and refresh today highlight after midnight"`

---

### Task 6: Protect `setupModal` during async save/import and add regression tests (`src/ui/setupModal.ts`, `src/main.ts`)

**Files:**
- Modify: `src/ui/setupModal.ts:6-65`
- Modify: `src/main.ts:131-142`
- Test: `tests/dialogs.test.ts`

- [ ] **Step 1: Write failing tests in `tests/dialogs.test.ts`**
  - `locks the setup dialog while saving credentials and reconciles auth state`: open setup modal on `needs_credentials`, submit client ID/secret with a deferred `bridge.save`, verify `#cancel` is disabled and `cancel` event does not close dialog; resolve `bridge.save` with `{ status: 'signed_out' }`, verify login button appears.
  - `imports a JSON credential file and requires two clicks to reset credentials`: verify `#pick` calls `bridge.pick` -> `bridge.importFile` and `#forget` changes to `'초기화 확인'` before calling `bridge.logout(true)`.
- [ ] **Step 2: Run `npm test` and verify the new tests FAIL**
  - Expected: FAIL (`#cancel` not disabled / Escape closed dialog while saving).
- [ ] **Step 3: Add `setBusy` (`dialog.dataset.saving`, button/input disabling) and always-reconcile `accepted(auth, form.isConnected)` in `src/ui/setupModal.ts` and `src/main.ts`**
- [ ] **Step 4: Run `npm test` and verify all tests PASS**
- [ ] **Step 5: Commit**
  - `git commit -m "fix(setup): lock setup modal during save/import and test credential setup flow"`

---

### Task 7: Clear stuck spinner in `SyncState.write()` and inline setup icon SVG (`src/api/syncState.ts`, `index.html`)

**Files:**
- Modify: `src/api/syncState.ts:142-150`
- Modify: `index.html:120-122`
- Test: `tests/syncState.test.ts`

- [ ] **Step 1: Write failing test in `tests/syncState.test.ts`**
  - `notifies listeners to stop the spinner if a write cancels an in-flight load and then fails`: track `changed` calls, start `sync.load(dec, 'timer')` (`loading === true`), run `sync.write` rejecting with `{ kind: 'api_error', message: 'bad' }`, assert last `changed` call observed `sync.loading === false`.
- [ ] **Step 2: Run `npm test` and verify the new test FAILS**
  - Expected: FAIL (last `changed` call still saw `loading === true`).
- [ ] **Step 3: Call `this.changed()` in `SyncState.write()` when cancelling `this.loading`, and replace `<img src="/src-tauri/icons/icon.png">` in `index.html:121` with an inline SVG data URI**
- [ ] **Step 4: Run `npm test && npm run build` and verify PASS + bundle size drop**
  - Expected: all tests pass, `dist/assets/` has no `icon-*.png`, JS+CSS+HTML build exits 0.
- [ ] **Step 5: Commit**
  - `git commit -m "fix(ui): clear spinner on cancelled load during write and inline setup icon SVG"`

---

### Task 8: Final Whole-Branch Review & Verification

- [ ] **Step 1: Dispatch a fresh reviewer subagent (`superpowers:requesting-code-review` + `ponytail-review`) against `git diff feat/windows-gcal-widget..HEAD`**
- [ ] **Step 2: Address any Critical/Important findings in one TDD pass**
- [ ] **Step 3: Run full verification (`npm test`, `npm run build`, `git status`, `git log --stat`)**
