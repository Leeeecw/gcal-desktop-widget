# Design Document: In-App Self-Updater (Windows NSIS)

## 1. Intent & Why
Currently, updating `gcal-desktop-widget` requires manually opening GitHub Actions, downloading the `windows-installer` artifact ZIP, extracting it, and running `*-setup.exe` by hand. The user runs the NSIS installed edition on Windows and wants to check for and apply new versions directly inside the running widget with one click.

## 2. Work Size
**Project** — spans four coordinated areas: Tauri v2 official updater integration in Rust, non-intrusive update UI/tray controls in TypeScript, signed GitHub Releases publishing in GitHub Actions, and a one-time Ed25519 signing key setup.

## 3. Goals
- **One-click in-app update for NSIS installations**:
  - Use Tauri v2's official `tauri-plugin-updater` with Ed25519 signature verification (`pubkey` in `tauri.conf.json`, `TAURI_SIGNING_PRIVATE_KEY` in GitHub Secrets).
  - Fetch update metadata from the repository's public GitHub Releases manifest: `https://github.com/Leeeecw/gcal-desktop-widget/releases/latest/download/latest.json`.
  - Apply updates via NSIS `passive` install mode (shows minimal progress bar, no wizard clicks, exits the running app, overwrites binaries in the existing install folder, and relaunches automatically).
  - Preserve all user data across updates: Windows Credential Manager OAuth credentials/tokens, `%APPDATA%\com.leeeecw.gcalwidget` (`window.json`, `events.json`), WebView2 `localStorage` appearance preferences (transparency & theme), and Windows autostart registration.
- **Background startup check + manual tray check**:
  - Automatically check once shortly after app startup in the background without blocking calendar load or login.
  - Add an **업데이트 확인** (`check-update`) item to the system tray menu for on-demand checks.
  - Background check failures (e.g., offline, GitHub unreachable) fail silently; manual tray checks always report clear Korean feedback (latest version already installed, update available, or network/check failure).
- **Non-intrusive, safe UI flow**:
  - When a newer version is found, display it in the existing top status banner (`새 버전 vX.Y.Z 사용 가능` + `업데이트` button) without interrupting an open edit dialog, login flow, or higher-priority auth/offline error banners.
  - While downloading/installing, show download progress (`업데이트 다운로드 중... N%`), prevent duplicate clicks/installs, flush window geometry (`desktop::flush`) before NSIS exits the app, and restore the UI with a clear Korean error if download or signature verification fails.
- **Automated signed GitHub Releases workflow**:
  - Add a release workflow triggered by version tags (`v*`, e.g., `v0.1.3`) or manual `workflow_dispatch` that builds the signed NSIS installer, generates `.sig` and `latest.json`, and publishes them to GitHub Releases.
  - Keep existing branch CI (`.github/workflows/windows-build.yml`) working **without** requiring signing secrets on normal branch pushes.

## 4. Non-Goals
- **Portable `.exe` self-replacement**: The user uses the NSIS installer edition. Portable `gcal-desktop-widget.exe` stays available as a CI artifact, and in-app auto-update targets NSIS installs only.
- **Silent forced restarts without user action**: Never auto-install/restart while the user may be reading or typing an event; installation always starts on explicit click of **업데이트**.
- **Rollback UI, beta/prerelease channels, or custom update servers**: Single stable channel via GitHub Releases `latest.json` only.
- **Windows Authenticode code-signing certificate**: Remains a personal unsigned Windows executable (Tauri's Ed25519 updater signature verifies update integrity inside the app, separate from Windows SmartScreen Authenticode).
- **Retroactively updating already-installed v0.1.2**: Existing v0.1.2 binaries have no updater; the first release containing this feature (e.g., `v0.1.3`) must be installed manually once, after which all subsequent releases update in-app.

## 5. Anti-Goals (Failure Conditions)
- Installing an unverified or tampered binary (must never bypass Tauri's Ed25519 signature check).
- Breaking normal branch CI pushes (`windows-build.yml`) when `TAURI_SIGNING_PRIVATE_KEY` is absent or in fork/PR runs.
- Losing window position/lock state, OAuth credentials, or unsaved edits due to an unexpected restart.
- Annoying offline error banners on every startup when the PC starts without internet.
- Exposing unnecessary updater/process privileges directly to the webview if Rust commands can mediate cleanly.

## 6. Constraints
- **Rust-mediated updater (no new npm dependencies or webview updater capabilities)**: Implement update check and download/install in Rust (`tauri-plugin-updater` crate only) behind narrow IPC commands (`check_update`, `install_update`) plus a progress event (`widget://update-progress`), avoiding `@tauri-apps/plugin-updater`, `@tauri-apps/plugin-process`, and broad webview permissions. *(Our call)*
- **Windows NSIS relaunch behavior**: On Windows NSIS, `tauri-plugin-updater`'s `install()` exits the app and hands off to NSIS, which relaunches the app after install completes. Window preferences must be flushed (`desktop::flush`) between `download()` and `install()` so exit never drops pending geometry changes.
- **Signing key & `Cargo.lock` bootstrap**:
  - **Keypair ownership (user-generated):** The user generates the Tauri Ed25519 keypair locally (`npx tauri signer generate`), registers `TAURI_SIGNING_PRIVATE_KEY` (and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` if passphrase-protected) in GitHub Repository Secrets, and supplies only the public key (`pubkey`) to commit into `tauri.conf.json` under `plugins.updater.pubkey`. The private key never enters this environment or chat logs. Implementation gates finalizing `tauri.conf.json` on receiving `pubkey`.
  - **CI `Cargo.lock` bootstrap (no local Rust):** Adding `tauri-plugin-updater = "2"` to `src-tauri/Cargo.toml` requires updating `src-tauri/Cargo.lock`. Because no local Rust/Cargo toolchain is available, the implementation includes a one-time Windows CI bootstrap (temporarily running `cargo generate-lockfile` / omitting `--locked` on the feature branch and uploading `src-tauri/Cargo.lock` as a CI artifact so it can be committed back to the repo, then restoring `--locked` in `windows-build.yml` and `release.yml`).
- **Release triggers & draft policy (`release.yml`)**: *(Our call)*
  - `push` of a `v*` tag (e.g., `v0.1.3`): verifies that the tag matches the shared SemVer version in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`, builds the signed NSIS installer + `.sig` + `latest.json`, and publishes a **live** GitHub Release (`releaseDraft: false`) so `releases/latest/download/latest.json` updates immediately.
  - `workflow_dispatch`: builds from the selected branch's current version (`v<version>`) and creates a **Draft** GitHub Release (`releaseDraft: true` by default, with an optional boolean input `publish` defaulting to `false`) so manual test runs never push an unverified build to installed users.
- **Single-instance & CSP**: Keep `tauri-plugin-single-instance` intact; keep CSP unchanged (all update HTTP traffic runs in Rust via `tauri-plugin-updater`, never from the webview).
- **Version synchronization**: `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json` must share the same SemVer version matching the git tag `vX.Y.Z` on release.

## 7. Approaches Considered
1. **Approach A: Tauri v2 official `tauri-plugin-updater` + GitHub Releases (`latest.json`)** — **Selected by user**
   - Pros: Built-in Ed25519 cryptographic signature verification, native NSIS passive install & relaunch lifecycle, minimal custom Rust/TS code, zero new npm packages when mediated through Rust commands.
   - Tradeoff: Requires one-time Ed25519 keypair generation and adding `TAURI_SIGNING_PRIVATE_KEY` to GitHub Repository Secrets, plus tagging releases (`v*`) to publish updates.
2. **Approach B: Custom GitHub Releases API fetcher + `*-setup.exe /S`** — Rejected
   - Pros: No signing key setup.
   - Tradeoff: No cryptographic signature verification against compromised artifacts/MITM, and requires hand-rolling download streaming, temp file cleanup, process shutdown/relaunch coordination, and NSIS error handling.

## 8. Decisions Made
### User Decisions
- Distribution target: **NSIS installer (`*-setup.exe`)** only.
- Mechanism: **Approach A** (`tauri-plugin-updater` + signed GitHub Releases).
- Signing keypair: **User generates locally**, adds private key to GitHub Repository Secrets, and provides only `pubkey` for `tauri.conf.json`.
- `Cargo.lock` update: **One-time Windows CI bootstrap** to produce `src-tauri/Cargo.lock`, then keep `--locked` enforced in CI.

### Our Calls (Please Check While Reading)
- **Rust-side updater commands (`check_update`, `install_update`)**: Keep updater logic in Rust (`src-tauri/src/updater.rs`) instead of adding JS plugins/capabilities — smaller surface area, zero new npm deps, and clean `desktop::flush()` right before NSIS exits the app.
- **Non-blocking UX & banner priority**: Startup check runs silently in the background (no error banner if offline); available updates show in the top banner only when no higher-priority state (`pending` login, `notice`, or `sync.issue` like expired auth/offline) occupies it, plus a manual **업데이트 확인** tray menu entry that always gives feedback.
- **Install guard during active edits/login**: Refuse starting an update install while an event save (`dialog.dataset.saving`) or OAuth login (`pending`) is in progress.
- **Separate release trigger from branch CI**: Keep `"createUpdaterArtifacts": false` as the default in `tauri.conf.json` so `windows-build.yml` stays secret-free on branch pushes, and enable `"createUpdaterArtifacts": true` only in the signed release workflow (`.github/workflows/release.yml`).
- **Release draft policy**: `v*` tag push publishes live (`releaseDraft: false`) after checking tag/version parity across `package.json`, `Cargo.toml`, and `tauri.conf.json`; manual `workflow_dispatch` defaults to a **Draft** release (`releaseDraft: true`, optional `publish: false` input) so manual builds cannot accidentally go live.
- **Two-step download then install**: Call `update.download(...)` first (reporting progress to the UI), then flush window prefs (`desktop::flush`) and call `update.install(bytes)` so any download/verification error keeps the app running safely.

## 9. Left to the Builder
- Exact Rust module structure (`src-tauri/src/updater.rs`), IPC payload shapes (`UpdateInfo`, `UpdateProgress`), and unit-test seams for mocking version comparison / state transitions on Linux without live GitHub calls.
- Exact banner & tray menu wording, progress formatting, and duplicate-check / single-flight locking in Rust and `src/main.ts`.
- Exact GitHub Actions YAML for `.github/workflows/release.yml` (using `tauri-apps/tauri-action` or explicit build + `latest.json` + `gh release create`, plus tag-version consistency check against `tauri.conf.json` / `Cargo.toml` / `package.json`).
- README update documenting the one-time signing key secret setup and how to cut a new release (`vX.Y.Z`).
