# Notes for coding agents

Fit Steam Importer is a desktop app with Tauri 2, a Rust backend in `src-tauri/src` and plain JavaScript modules in `ui`. The full technical reference is [docs/developers.md](docs/developers.md); this page is the short version, plus the traps that cost time before.

## Rules

- Windows builds and releases use PowerShell 7 (`pwsh`) for the scripts. On Linux and macOS follow [Desktop builds](docs/developers.md#desktop-builds). Keep host integration in `src-tauri/src/platform`. Deck commands always target SteamOS.
- Never put private data in the repo, tests, logs you paste or screenshots: IP addresses, Steam IDs, user names, emails, keys, passwords. The repo is public.
- Never print or read the updater signing key or Deck credentials. The user types their own.
- Never force-kill Fit (`Stop-Process`, `taskkill /F`). Close it with `scripts\close-fit.ps1` (`Close-Fit`), which sends WM_CLOSE and refuses while Fit is busy.
- When killing processes during tests, kill only Fit's own `ssh.exe` children, never other ssh sessions.
- No admin prompts. Nothing in the build, tests or app needs elevation.
- Ask before downloading anything new (crates, npm packages, tools) unless the task asked for it.
- Do not tag or publish a release unless the user asked for one.
- Commits go straight to `main` (the owner has a ruleset bypass). Conventional Commit titles, no attribution lines.

## Start

```powershell
npm ci                                   # node tools: tsc, Playwright, the UI tests
. .\scripts\toolchain.ps1                 # finds cargo and sets $script:Cargo
& $script:Cargo build --manifest-path src-tauri\Cargo.toml
```

`toolchain.ps1` picks `FIT_TOOLCHAIN`, then a portable toolchain under `Documents\Codex\...\tauri-build`, then `cargo` on PATH. `cargo` is usually **not** on PATH, so always go through `$script:Cargo`. The Rust version is pinned in `rust-toolchain.toml`.

Run the installed app with your build:

```powershell
.\scripts\build.ps1 -Install              # tests, release build, graceful close, swap exe, start, check startup
```

It installs to `D:\Games\Fit Steam Importer.exe` (`-Target` to change) and keeps the user's data in `%LOCALAPPDATA%\local.fit.steamimporter`. If tests fail it stops and the installed app is not touched.

## Develop

- **Checks**: `.\scripts\test.ps1` runs everything CI runs (cargo test, fmt, clippy `-D warnings` with pedantic lints, tsc, node UI tests, Playwright screenshots and overflow checks, CLI smoke test). `-Only rust|lint|ui` runs one group. Run it before every commit.
- **Format**: `& $script:Cargo fmt --manifest-path src-tauri\Cargo.toml`. Many clippy findings fix themselves with `& $script:Cargo clippy --fix --allow-dirty --manifest-path src-tauri\Cargo.toml --all-targets`.
- **Commands and types**: every Tauri command is `area_verb` in `src-tauri/src/commands/<area>.rs`, listed in that file's `handler()` and in `commands/bindings.rs`. After adding or changing one, regenerate `ui/bindings.ts` with `$env:FIT_WRITE_BINDINGS=1` and `& $script:Cargo test --manifest-path src-tauri\Cargo.toml --lib bindings` (a test fails while it is stale). Disk, network or SSH work belongs in an `async` command that runs it through `crate::blocking`; a test enforces this.
- **UI logic** goes in a `ui/*-model.js` file without DOM access, tested in `ui-tests/*.test.js`. Screens are checked in `ui-tests/visual/screens/*.mjs` (wired into `shots.mjs`).
- **Live data**: the backend owns the state; the window gets `fit://delta` events from `live.rs`. Do not add polling in the UI.
- **Real app checks**: `.\scripts\real-check.ps1` opens the installed app with a debugging port and only looks. `.\scripts\deck-chaos.ps1 -Game "D:\Games\<game>"` breaks a Send to Deck copy on a real Deck on purpose and checks it is repaired; it changes files on the Deck, so run it only when the user asked for Deck testing. Both restart Fit normally at the end.
- **Env switches**: `FIT_NO_AUTO_SYNC=1` (no automatic Deck updates), `FIT_DATA_DIR` and `FIT_LOG_DIR` (throwaway data and logs for tests).
- **Logs**: `%LOCALAPPDATA%\local.fit.steamimporter\logs\fit.<date>.log` (tracing), `debug.log`, `crash.log`.

### Traps

- **Line endings**: files are LF. Python on Windows writes CRLF in text mode; use `io.open(path, 'w', encoding='utf-8', newline='')`. A stray CRLF broke the command routing test once.
- **Backslashes** get mangled through Bash heredocs and `node -e`. Write files with an editor tool or a script file, and use forward slashes in JS paths.
- **Git Bash ssh** has no agent. Use `C:/Windows/System32/OpenSSH/ssh.exe` with `-o BatchMode=yes` and Fit's `deck_known_hosts`. A process started from Git Bash can inherit a bad `SSH_AUTH_SOCK`; remove it before starting Fit from a script.
- **Cargo.lock**: tests run with `--locked`. After changing a version or dependency, run `& $script:Cargo update --manifest-path src-tauri\Cargo.toml --workspace` (or `-p <crate>`) so the lock file matches, or every Rust step fails.
- **C dependencies** may not link with the portable toolchain (zstd-sys failed on missing SSE intrinsics). Prefer pure Rust crates.

## Release

1. Move the **Unreleased** notes in `CHANGELOG.md` under `## [x.y.z] - <date>` and update the compare links at the bottom.
2. Bump the version in `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, then run `& $script:Cargo update --manifest-path src-tauri\Cargo.toml --workspace` so `Cargo.lock` follows.
3. `.\scripts\test.ps1` must print **All checks passed** before you commit. Commit and push to `main`.
4. Wait for CI on that commit: `gh run list --workflow CI --branch main --limit 1`, then `gh run watch <id> --exit-status`. Do not tag on red.
5. Tag and push: `git tag vX.Y.Z`, `git push origin vX.Y.Z`. The Release workflow builds, signs and attaches the installer, MSI, `.sig` files and `latest.json` to a **draft**.
6. Check the draft (`gh release view vX.Y.Z`), then publish it: `gh release edit vX.Y.Z --draft=false --latest`. Only then do installed copies see the update.

Dependabot pull requests merge themselves when CI is green (`.github/workflows/dependabot-auto-merge.yml`). One that stays red needs code changes: make the bump on main yourself, and Dependabot closes its pull request.

CI failures that are not about our code: the Dependencies job (`cargo deny`) fails on new RustSec advisories. Read the advisory, update the crate (`cargo update -p <crate>`), and check with `cargo tree -i <crate>` whether it reaches the app at all.

## Update the docs

Change the docs in the same commit as the code. Write plainly, for a person, not for a spec.

| Change | Where |
| --- | --- |
| Anything a user notices | `CHANGELOG.md` under **Unreleased** |
| A feature or how Fit compares | `README.md` (features and "How it works") |
| How to use something | `docs/getting-started.md`, `docs/steam-deck.md`, `docs/streaming.md`, `docs/collections.md` |
| A problem and its fix | `docs/troubleshooting.md` and `docs/faq.md`; for the Deck, "Something went wrong" in `docs/steam-deck.md` |
| Modules, data files, scripts, tests, CI, release | `docs/developers.md` |
| A rule or trap for agents | this file |

README prose avoids "-", ";" and ":" in sentences (the owner's style). README screenshots come from `npm run readme-shots` (sample account, public Steam art) or `readme-shots:sample`, never from the real app or its data.
