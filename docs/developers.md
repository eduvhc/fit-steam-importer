# For developers

This page is the technical reference: how Fit is built, every option, the command line, the tests and the build. For everyday use, start with [Getting started](getting-started.md). Coding agents (and people in a hurry) can start with [AGENTS.md](../AGENTS.md): how to start, develop and release, and the traps.

## Desktop builds

Windows is the release platform. Linux and macOS builds are experimental. The CI matrix builds and tests the Rust app on all three platforms. The Linux and macOS jobs do not publish installers. The web interface ships in `ui/` and needs no bundler.

- **Windows** — Use the PowerShell build and test scripts below.
- **Ubuntu 24.04** — Use a graphical session with WebKitGTK 4.1. Install `build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev openssh-client libsecret-tools xdg-utils`. Saving credentials requires an unlocked Secret Service keyring.
- **macOS** — Install the Xcode command line tools. Fit uses the system WebKit, OpenSSH and Keychain.

With rustup and the repository toolchain, run these commands from the repository root on Linux or macOS.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo build --release --locked --manifest-path src-tauri/Cargo.toml
./src-tauri/target/release/fit-steam-importer
```

For frontend tests, run `npm ci` and use the test scripts in `package.json`. Headless WSL can run the Rust tests. Opening the desktop window requires a working graphical session. SSH tests use disposable local servers. The full copy fixture emulates SteamOS with GNU tools on Linux and Windows.

Host helpers in `platform/` handle paths, process inspection, credentials and opening files. On Unix the default folder is `~/Games`. Set `FIT_STEAM_DIR` to a custom Steam root containing `config/loginusers.vdf` if discovery fails. Native programs need execute permission. Running Windows games locally requires Wine on Unix. Send to Deck targets Windows executables for Proton. Quit Steam manually when prompted on Unix. The built-in updater and Windows installer remain specific to Windows.

## How it fits together

```mermaid
flowchart LR
  F[Games folder<br>D:\Games] --> Fit((Fit))
  S[Steam library<br>appmanifests] --> Fit
  Fit -->|non-Steam shortcuts + artwork| PC[Steam on this PC]
  Fit -->|apps + covers via web API| V[Vibepollo<br>streaming host]
  V -->|Moonlight stream| TV[TV and other clients]
  Fit -->|SSH: shortcuts + artwork| D[Steam Deck]
```


Fit is a Tauri desktop app for adding installed PC games to Steam as non-Steam shortcuts. The importer, jobs and watchers are written in Rust. The window is plain HTML, CSS and JavaScript modules in Tauri's WebView.

## Use

1. Open **Fit Steam Importer.exe**. It scans **D:\Games** by default. Choose **Browse** to change folders.
2. Right-click an untested launcher and choose **Test launch**, or use **Add to Steam** to import. The game menu checks the selected launcher each time it opens. Confirmed tests persist across rescans and app restarts. Fit reuses them while the executable, working directory, and arguments match.
3. Confirm when each game's main menu opens. If Windows cannot close the game cleanly, quit from the game's menu and confirm that it closed.

Select a cover in **Library** to see its banner, status, and launcher details. Use **All games** to filter the collection by status. Right-click a game (or focus its cover and press Shift+F10) to test only that launcher, clear its current-user **Run as administrator** compatibility flag, rename it, open its folder, copy its path, or select another executable inside the game folder. For an existing Steam shortcut, Fit updates its target and keeps its ID and artwork. For a new game, Fit saves the choice in its fit-import.json file.

The app checks for changes to the folder and Steam shortcuts every few seconds while idle. It preserves existing shortcuts, obtains artwork from Steam, and steps aside when a launcher or Store match is ambiguous. With **Restart Steam automatically** enabled, it checks Steam is idle, saves a copy of the previous shortcut file, and restarts Steam after saving. Steam is required to be signed in on this PC.

## Which folders count as games

Each folder directly inside the games folder is treated as one game, except:

- folders whose names start with `_` or `.`, such as **_covers**;
- software projects and tools, recognised by a **Cargo.toml**, **package.json**, **.git** or **src-tauri** inside them, such as this app's own source folder;
- any folder that contains an empty file named **fit-import-ignore**.

The same rule applies to scanning, adding to Steam and adding to Vibepollo.

## Library, Steam and Vibepollo

The library shows every installed Steam game (read from each Steam library folder's appmanifest files) and every game in the games folder, in one cover grid. Filter it by **All games / Steam / Non-Steam** and by **In Vibepollo / Not in Vibepollo**.

Each cover carries badges:

- Non-Steam games show their Steam shortcut status, such as **In Steam**, **Ready to test** or **Needs review**. Steam grid artwork (portrait, banner, hero, logo) is fetched only for these games when they are added to Steam.
- Every game shows **In Vibepollo** when **C:\Program Files\Apollo\config\apps.json** has a tile for it, or **Synced by Vibepollo** when the tile was created by Vibepollo's own Steam sync. Steam games are matched by Steam app ID or name, other games by executable path or name.

Right-click a game to add it to or remove it from Steam (non-Steam games only) or Vibepollo. To act on every game in the grid, press Ctrl+A (or **Select all games shown** in Ctrl+K) and right-click, for example to add all non-Steam games to Steam.

Vibepollo changes:

- Steam games launch with `cmd /c start "" steam://rungameid/<id>`, like Vibepollo's own entries. Games synced by Vibepollo are never duplicated, replaced or removed.
- Other games launch their executable directly. The GTA Trilogy (three tiles), GTA IV, Metal Gear Solid Delta, Stellar Blade and AC Black Flag Resynced folders use fixed launchers and Store search terms.
- Covers are saved as PNG in **_covers** inside the games folder, from Steam's local library cache, the Steam grid portrait or the Steam Store. Delete a cover to fetch it again.
- Tiles keep their ID when re-added under the same name, so Moonlight pairing stays intact.
- Changes go through the Vibepollo web API on this PC (https://localhost:47990), the same API its web UI uses. No administrator prompt or service restart is needed. Vibepollo's self-signed certificate is accepted only for localhost.
- The first change asks for the Vibepollo web UI user name and password. Fit checks them and keeps them in Windows Credential Manager under **Fit Steam Importer/Vibepollo**. Sign out in Settings → Streaming.
- Without a saved sign-in, badges are read from apps.json (read-only).

## Library, selection and actions

The sidebar filters the library by source or collection. The grid and list share selection state and keyboard controls. The view and sidebar preferences use local storage.

The 52 px title bar holds the Fit mark, sidebar toggle and search. Steam Deck, Activity and Settings use one navigation element. The navigation module moves it into the title bar when the sidebar collapses. Ctrl+K or Command+K opens the palette.

Opening a cover shows the game page. Connections holds Steam, streaming and Deck actions. Files & artwork holds the path and removal choices. History lists recent events. Switch tabs with Left, Right, Home or End. Escape returns to the library.

Ctrl+click adds or removes a game from the selection without leaving the grid, Shift+click selects a range, and Ctrl+A selects every game in the grid. Right-click the selected games for bulk actions.

The bar along the bottom appears only while something runs. It shows the current operation, a progress bar and "N of M"; click it to open recent activity.

## Settings

Open Settings from the sidebar or the compact toolbar. The five pages are Overview, Library, Streaming, Steam Deck and About & logs. Appearance is stored locally in `fit.appearance`. The operating system preference takes effect in System mode. Backend preferences stay in `settings.json`.

- **Overview**: one status card each for PC Steam, Streaming (Vibepollo), Steam Deck, Artwork (SteamGridDB) and the Games folder. Each card has an icon, a chip (**Connected**, **Needs attention** or **Off**) and one line. A card has a button (**Fix**, **Sign in** or **Connect**) only when something is missing. Below the cards are three switches: Scan when Fit starts, Sync the Deck automatically and Restart Steam automatically. Overview has no Advanced section.
- **Library**: games folder (Browse…, Scan now), Sort games by, Cover size, and the SteamGridDB card with the key field (Test, and a red **Remove key** text button). Its collapsed **Advanced** section holds:
  - *Scanning*: Rescan when the folder changes, and what gets skipped.
  - *List*: Collection order, Show status badges, Expand every collection, and Collections on Steam (PC) → Sync now.
  - *Covers*: Prefer Steam's local library cache, Use SteamGridDB for missing covers, the SteamGridDB filters, **Repair covers** (opens Fix all) and the covers folder.
  - *Launch test*: the three wait times, with − and +.
  - *Uninstall*: Delete permanently.
- **Streaming**: the Vibepollo card (signed in as…, Test, and a red **Sign out** text button) and the paired **Devices** (see below). **Advanced** holds the Web UI address, Force Steam sync, Send picked capsules to Vibepollo and Maximum cover file size.
- **Steam Deck**: the Deck card (Sync now, with **Test connection** and **Last sync** as small text buttons next to it), Steam Deck integration, Deck address and Deck user. **Advanced** holds:
  - stream options: PC name in Moonlight, resolution, frame rate and bitrate;
  - the two collection names, Kind collections on the Deck, and Excluded apps with Restore;
  - a red danger zone with Remove all from the Deck, which asks first.
- **About & logs** (a small link at the bottom of the sidebar): version, games folder, Check for updates, Troubleshoot, Report a problem, README, Steam install folder, account and shortcut file, the app data folder, the technical log, Keep history, the command line, icon credits, and Clear history in a danger zone.

Each device on the Streaming page is one row: its icon (Deck, TV, phone or PC), name, *Online* or *Offline · seen 3 hours ago*, and an access chip (*Game streaming*, *Full access* or *Custom*). Clicking the row opens a sheet with one thing per line, top to bottom:

1. **Access**: Game streaming (recommended) or Full access.
2. **Customize** (collapsed): every permission, grouped under Actions, Operations and Inputs, plus Allow client commands.
3. **Display** (collapsed): Screen mode for this device.
4. **Device**: Name (Enter saves) and **Unpair this device** in red. Unpairing asks first, because a device can only come back by pairing again in Moonlight with a new PIN.

Changes are saved through the Vibepollo API and apply the next time the device connects.

| Option | Default |
| --- | --- |
| Games folder | D:\Games |
| Scan when Fit starts, Rescan when the folder changes, Restart Steam automatically | On |
| Sync the Deck automatically, Steam Deck integration | On, deck@steamdeck.local |
| Wait for a game window / responsive for / grace period | 90 s / 5 s / 8 s |
| Collection order, Sort games by, Cover size | Non-Steam games first, Alphabetical, 150 px |
| Maximum cover file size | 1 MB |
| Static images only | On |
| Keep history | Last 200 events |
| Delete permanently | Off |

**Ctrl+K** finds single settings too: type part of a name or description (for example *bitrate*) and Enter opens the page, unfolds the section and focuses the field. Links elsewhere in the app (the Deck chip, "Set up the Steam Deck", the artwork picker's SteamGridDB line) open the right page the same way: Settings scrolls to the field, focuses it and pulses it in Steam blue for about a second (a static outline when Windows asks for reduced motion). Old page names (General, Integrations, Covers, Clients, Activity, Advanced) still resolve to the page that now holds them.

## Covers

Every cover is checked before it is used, both in Fit and for Vibepollo. An image is rejected when it is tiny in bytes or pixels, nearly a single flat colour (Steam's grey placeholder), or not a cover shape. Fit then tries the next source: Steam's local library cache (library_600x900_2x, library_600x900, library_capsule, including hashed subfolders), the Steam CDN 600x900_2x and 600x900, the store capsule, and the store library_capsule or header (letterboxed). If all of them fail, it draws a title card. Covers are saved as 600x900 PNG files under 1 MB in D:\Games\_covers.

Vibepollo's own Steam sync sometimes saves a placeholder, for example a flat grey box for Battlefield 6. When you are signed in, each scan checks the synced entries. Fit saves a good cover as _covers\steam_<id>.png and points the entry's image-path at it through the web API, without admin rights. It keeps the steam-managed fields, the uuid and the position. Then it asks Vibepollo to sync again (/api/steam/force_sync) and confirms the fix stayed. Activity shows **Cover fixed**. If Vibepollo puts its own cover back, Activity shows **Cover reverted by Vibepollo** and the game gets a ! badge, and the next scan applies the fix again. Without a sign-in, a bad cover only gets the ! badge.

Vibepollo's Steam sync always resets image-path on synced entries, so changing the path through /api/apps does not last. Its own cover file (config\covers\steam_<id>.png) is only rebuilt when Steam's cached capsule changes. When the path fix is reverted, Fit uploads an IGDB cover (from the LizardByte GameDB index Vibepollo's cover finder also uses) into that file with /api/covers/upload; Vibepollo only accepts images.igdb.com URLs there. Fit checks the file again after a forced sync, and every scan re-checks it.

Moonlight caches box art per app and does not re-download it on its own. Vibepollo's image-version for a synced entry tracks Steam's source file, not the picture, so it does not change. A client that already cached a placeholder needs its box-art cache cleared, or the PC removed and added again. Activity says this on every **Cover fixed** entry.

## Recent activity

There is no Activity page. The Activity button opens a slim **Recent activity** drawer. A red dot on the button means something failed since you last looked. The drawer lists the latest 15 entries, with failures from the last week first; **Show all** lists the whole history (up to 200 entries, newest first). While something runs, a progress row sits at the top. Escape, × or the clock button closes it.

Every entry has an area: **game** for something that happened to one game, or a system area (Steam Deck, Vibepollo, Steam, collections, covers, or Fit itself). Game entries show the game's cover. System entries show a coloured icon tile for their area instead, never an empty cover. Each entry has a one-line summary, a relative time (hover for the exact time) and the technical text behind **Details**. Quick actions appear where they help: **Open game**, **View sync steps** (opens the last Deck step panel), **Retry sync** after a failed or cancelled Deck sync, and **Retry** after a Vibepollo error. Entries saved by older versions in activity.json have no area; Fit infers it from the entry's game, kind and message when it loads them, so the file stays compatible. Each game page shows that game's last five entries under **History**. Keep history, Clear history and the technical log live in **Settings → About & logs**. A failure that repeats shows one notification with a ×count instead of a pile.

While Steam restarts it has no signed-in account for a moment. A rescan in that window keeps the current library on screen, shows **Waiting for Steam…** in the footer and retries after 2, 4, 8 and then every 15 seconds for about two and a half minutes before reporting an error.


The history lists game operations only: adds, removals, launch tests, cover and artwork changes, and errors. Account and connection events (sign-in, sign-out, Steam restarts, Vibepollo syncs, connection tests) go to the technical log and show briefly as a notification.

Only one copy of the app runs at a time; launching it again brings the open window to the front.

## Layout and design

The window works from 800×600 up to 2560×1440 without sideways scrolling. Cards use a fluid grid with a minimum and maximum width based on **Cover size**. Below about 920 px Settings shows its pages as a tab row above the content instead of a sidebar, the game page's buttons wrap, and the availability steps stack. On short windows the hero shrinks. Dialogs and sheets never grow past the window and scroll inside.

On covers without artwork the game's name sits at the bottom over a dark fade, and the badge stack stays in the top half, so hover labels never cover the name. Notifications always show above everything else, including Settings and other dialogs, and can be dismissed there.


### Game page, notifications and keyboard

- The big button on a game page is always the next useful step: **Fix cover** when Vibepollo is missing the cover, **Choose executable** when the launcher is unclear, **Add to …** when something is left to add, then **Test launch** or **Manage artwork**. Next to it there are at most two text buttons: **Change artwork** and a red **Remove…**, which opens a small sheet listing only what applies (Remove from Steam, Stop streaming, both, Don’t sync to Deck, Uninstall…). Uninstall always asks first; removals offer Undo instead. There are no ⋯ or overflow menus anywhere: every action is also on the game's right-click menu and, while a game page is open, in Ctrl+K as "<game>: <action>". The Settings card actions are in Ctrl+K too (Steam Deck: Test connection, Steam Deck: Last sync, Vibepollo: Sign out, SteamGridDB: Remove key).
- **Fix cover** (the button and the banner's **Fix**) repairs only that game: it re-encodes or rebuilds its cover in `_covers`, saves only that app's image path through the Vibepollo API (keeping every other field), and copies the cover into Steam's grid as the capsule only when the capsule is missing or broken; Steam library games keep Steam's own artwork. Progress shows in the bottom bar and the result is recorded in Activity for that game. To repair every game at once, use **Fix all** (also from **Settings → Library → Advanced → Repair covers**); it is the only bulk fix.
- **Fix all** in the **Needs attention** header (or Ctrl+K → Fix all) runs every fix one after another in a step panel: each broken cover, each game that is on the PC but does not stream yet (added to Vibepollo), and then one Steam Deck update when anything there changes. Each waiting item has **Skip**; **Stop after this step** ends the run early. A notification sums it up (fixed, failed, skipped).
- The app uses three plain places everywhere: **On my PC** (in Steam on this PC), **Streams to TV & Deck** (set up in Vibepollo) and **On the Deck** (in the Steam Deck's library). Buttons say **Add to Steam**, **Stream to TV & Deck**, **Stop streaming** and **Update the Deck now**. **ui/words.js** holds these words and `plain()`, which rewrites Activity titles and notifications the same way (for example *Added to Vibepollo* becomes *Now streams to TV & Deck*). Terms like shortcut, capsule, image-path and app ID appear only under **Details** and in Settings.
- **Undo instead of “Are you sure?”**: removing games from Steam or streaming, taking a game off the Deck, adding to, removing from or deleting a collection, and changing a setting all happen at once and show a notification with **Undo** for 8 seconds. Undo puts things back exactly: before a Steam removal Fit keeps the bytes of shortcuts.vdf and the game's grid artwork and writes them back (only if nothing else changed the file in between; otherwise it says so and changes nothing); before a Vibepollo removal it keeps each deleted app's full JSON and saves it again with the same uuid and settings (`undo_removal`, **src-tauri/src/undo.rs**). Collections and settings go back to the saved copy from before the change; several setting changes within 8 seconds share one Undo. Uninstall still asks first, since files are deleted.
- **Sync the Deck automatically** (Settings → Overview, on by default): when the Deck comes back online and games are waiting to be added to or removed from it, Fit updates it in the background. The first check after Fit starts only notes whether the Deck is there, so starting Fit never updates the Deck by itself. Before updating, Fit asks the Deck whether a game is running (`pgrep -f 'SteamLaunch AppId='`); if one is, it waits and tries again on each check while the Deck stays online. Every Deck update, manual or automatic, also leaves Steam on the Deck open while a game runs there instead of restarting it. A small chip in the title bar shows **Deck online**, **Deck offline**, **Updating the Deck…** or **Deck · update waits**; click it for the Deck settings. An automatic update that changed nothing is only written to the technical log; one that changed something, or failed, shows a notification and an Activity entry. Setting `FIT_NO_AUTO_SYNC=1` in Fit's environment turns automatic updates off for that run (scripts\real-check.ps1 does this).
- **Drag and drop**: drop a game folder or its .exe onto the window. A full-window **Add to library** overlay appears while you drag (only for files, so dragging covers into collections is unaffected). The WebView does not reveal where a dropped item lives, so Fit looks for it by name in the games folder (`inspect_drop`). A folder that is there but not in the library yet is scanned first; then the usual add runs for whatever is missing (Add to Steam, Stream to TV & Deck, or both, with the usual cover lookup), and the game page opens. A game that is already set up just opens; one without a clear .exe asks you to choose it. Anything that is not in the games folder is refused unless you confirm: Fit then asks you to pick it, adds its folder to **Games from other folders** and scans it. Other files are refused with a short note.
- **First start**: Fit checks Steam, Vibepollo, the Deck and the games folder (the same checks as the cards on **Settings → Overview**). If a required one is missing, it opens **Troubleshoot**, which is also in **Settings → About & logs**, in search and in Ctrl+K.
- **Ctrl+K** opens a command palette that works without the mouse. Type to search games and actions with fuzzy matching (letters in order; word starts and prefixes rank higher, so *mgs* finds METAL GEAR SOLID). Actions: Update the Deck now, Fix all, Scan the games folder, Open Activity, Troubleshoot, Report a problem, each Settings page and every single setting. ↑/↓ (and Page Up/Down) move, Enter runs, Esc or Ctrl+K closes. Choosing a game opens its page.
- **Connections** marks each step with a check (done), a warning (not yet) or a grey dot (waiting or off). Click a step to see what it means and what you can do, for example Add to Vibepollo, Remove from Steam or Sync the Deck now.
- A **Needs attention** banner has its own **Fix** button. The title is capped at two lines, with the full name in its tooltip. **Location** shows the path with **Copy** and **Open folder**.
- Notifications appear at the top centre, one line each, at most two at a time. Only things that just happened are shown; older events stay in recent activity. They close after about five seconds, errors stay until dismissed, and **Details** opens the drawer.
- Cover badges show only exceptions: a warning, **Not in Steam**, **Not streaming** or **Not on the Deck yet**. A game that is everywhere has no badges and shows a **Ready everywhere** check on hover. Names wrap to two lines, with the full name as a tooltip when cut. Covers without artwork always show the name on the cover and a **Find artwork** action on hover; **Fix all** offers SteamGridDB art for them.
- Sidebar rows have icons (library, Steam, gamepad, collection). The automatic groups explain on hover that they fill themselves. A collection that syncs to the Deck shows a Steam Deck icon ("Syncs to Steam Deck"). The title bar Deck chip is the Steam Deck logo with a status dot.
- Settings shows **Saved** briefly after each change. Launch test times are seconds with − and + buttons.
- Keyboard: **/** jumps to search, **Esc** closes dialogs and menus and clears a search, and the arrow keys move between covers.

## Uninstall

**Uninstall** on a non-Steam game's page or in its right-click menu opens a preview first. It lists what goes and how big each part is: the game folder, the Vibepollo app with Fit's cover, the Steam shortcut and its artwork, the Steam Deck shortcut (removed now if the Deck answers, otherwise on the next Deck sync) and Fit's own metadata.

Optional leftovers are folders and shortcuts whose name matches the game exactly, in AppData, Documents, Saved Games and the Start menu and desktop. They are never ticked by default, and folders that look like saves are marked.

- The game folder goes to the Recycle Bin. **Settings → Library → Advanced → Delete permanently** deletes it instead.
- Fit only removes a real folder inside the games folder. It refuses links and junctions, drive roots and anything outside the games folder, and it refuses while the game is running or Steam is busy.
- Cancel stops between steps, never during a removal. The steps show live in the same panel as Deck syncs, and the history records the uninstall with the space freed.

From the command line, `--cli uninstall <game> --dry-run` prints the preview and changes nothing. A real uninstall needs `--yes`.

## Command line

The same exe has a headless mode that uses the app's own backend, opens no window and changes nothing:

    "Fit Steam Importer.exe" --cli <command> [--json] [--games <folder>]

| Command | What it prints |
| --- | --- |
| scan | Every game the app would show after a scan: status, Steam or non-Steam, Vibepollo badge, plus problems found. |
| status | Steam folder, account, shortcut and library counts, whether Steam runs; Vibepollo sign-in and app count; SteamGridDB key; Steam Deck target. |
| plan-sync | What **Sync now** would add, update and remove on the Steam Deck, read over SSH, with the collections it would write. Prints the Connecting, Reading and Planning steps as they finish. |
| sync --dry-run | Every **Sync now** step: connects, reads and plans, then marks each write step as skipped. `sync` without `--dry-run` is refused; use the app to change the Deck. |
| doctor | One line per dependency (app data, WebView2, games folder, Steam, shortcuts, grid, Vibepollo sign-in and web API, SteamGridDB, OpenSSH, Deck) with [ok] or [FAIL]. |
| clients | Devices paired with Vibepollo: online, last seen (UTC), permission preset or list, display mode and client commands. |
| uninstall <game> | What uninstalling would remove, with sizes, with `--dry-run`. `--yes` uninstalls for real. |

`--json` prints the same report as JSON. For plan-sync and sync, text mode prints one line per step (`[ok]`, `[FAIL]`, `[skip]`, `[stop]`, the duration and a summary, with details indented below), and JSON adds a `steps` array with the same fields as the app's panel; a failed run adds `error` and `problem` and exits with 1. `--games` scans another folder. Exit codes: 0 success, 1 a failed check or error, 2 a usage error. In headless mode Fit never repairs covers, writes caches, logs to debug.log or touches the single-instance lock, so it can run while the app is open. Settings are read from the app data folder; set `FIT_DATA_DIR` to use another one.

The exe is a Windows GUI program, so it attaches to the console it was started from. cmd and PowerShell do not wait for GUI programs, so the output can appear after the next prompt. Pipe the output, for example `& "D:\Games\Fit Steam Importer.exe" --cli status | Out-String`, or use `start /wait` in cmd, to wait for it.

## Resolve an ambiguous launcher

Put a file named **fit-import.json** in the affected game's own folder. Paths are relative to that folder. Each launch argument is a single token.

    {
      "name": "Example Game",
      "executable": "Binaries/Win64/Example.exe",
      "workingDirectory": "Binaries/Win64",
      "storeId": 12345,
      "args": ["-dx12"]
    }

Use the real Steam Store app ID for artwork. A shortcut is imported only after a game window is responsive, you confirm its menu, and the test process closes. The direct launch test verifies the executable, working directory, and arguments. Any third-party Steam or launcher integration still needs a first launch from Steam itself.

## Build from source

The packaged Windows executable uses Microsoft Edge WebView2. Building requires the Rust MSVC toolchain and the normal Tauri Windows build tools. The source also includes the generated frontend so you can build the native shell directly.

    cargo build --release --locked --manifest-path src-tauri/Cargo.toml

### Build script

`scripts\build.ps1` builds the release exe with whichever toolchain it finds first:

1. the folder in the `FIT_TOOLCHAIN` environment variable;
2. a portable `tauri-build` toolchain under `Documents\Codex` (cargo, rustup, LLVM and the xwin Windows SDK; the script sets the linker, SDK and resource-compiler variables for it);
3. `cargo` on PATH, for a normal rustup MSVC install.

Run it from any folder:

    powershell -ExecutionPolicy Bypass -File scripts\build.ps1            # build only
    powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Install   # test, build and install

`-Install` runs the tests first (`scripts\test.ps1`) and stops if any fail. Then it closes the running app gracefully with `scripts\close-fit.ps1` (see [Closing Fit](#closing-fit); if Fit is in the middle of a change it prints why and stops, never force-closing), backs up **D:\Games\Fit Steam Importer.exe** to the temp folder, swaps in the new exe in place (nothing is uninstalled; user data in the app data folder stays as it is and the script checks the Deck key, known hosts and settings are still there) and starts it. If the window does not open, the backup is put back and started instead. If it opens, the script checks debug.log for the startup scan and deletes the backup. `-Target` installs to another path.

Game artwork is fetched at runtime from Steam. The app does not download, run, or install games from the internet. The only other download is Fit's own signed update (see [Updates](#updates)).

## Continuous integration

`.github/workflows/ci.yml` runs on every push and pull request to `main` as four parallel jobs, each running one group of the same script you run locally (`scripts\test.ps1 -CI -Only <group>`; with no `-Only` it runs everything):

| Job | Runner | What |
| --- | --- | --- |
| Format and clippy | windows-latest | `cargo fmt --check`, `cargo clippy -D warnings` |
| Rust tests and CLI smoke test | windows-latest | `cargo nextest run` (plain `cargo test` locally when nextest is not installed), the CLI smoke test |
| UI tests, types and screenshots | windows-latest | `tsc`, the node UI tests, the Playwright screenshots (Chromium cached) |
| Dependencies | ubuntu-latest | `cargo deny` (RustSec advisories, licenses, sources; `src-tauri/deny.toml`) and `cargo machete` (unused dependencies) |

`-CI` makes Playwright required (a missing install fails instead of skipping the screenshots). No step talks to a real Steam, Vibepollo or Deck; the Rust tests use the fakes in `fakes.rs`, and the smoke test uses a throwaway `FIT_DATA_DIR`, and `FIT_LOG_DIR` keeps test logs out of the real log folder. The screenshots are uploaded as the `screenshots` workflow artifact for a week.

Other workflows: **CodeQL** (Rust, JavaScript/TypeScript and the workflows themselves, on push, pull requests and weekly) and **OpenSSF Scorecard** (weekly). Dependabot (`.github/dependabot.yml`) opens one grouped pull request a week each for cargo, npm and GitHub Actions (bigger version jumps come as their own pull requests); the pinned specta release candidates are updated by hand. **Dependabot auto-merge** (`.github/workflows/dependabot-auto-merge.yml`) turns on auto-merge (squash) for every Dependabot pull request, so it lands by itself once every required check passes; a red check leaves it open. Main requires branches to be up to date, so after each push to main the same workflow comments `@dependabot rebase` on Dependabot pull requests that fell behind. When an update needs code changes (like reqwest 0.13's `query` feature), apply it on main by hand; Dependabot closes its pull request when it sees the new version.

Every action is pinned to a commit SHA with its version in a comment, workflows default to read-only `contents`, and checkout does not keep credentials. To bump an action, take the new tag's commit from its releases page and update both the SHA and the comment (Dependabot does this for you).

### Toolchain

- **Rust**: `rust-toolchain.toml` pins the stable release (with rustfmt and clippy); rustup installs it on first use. Bump it after each stable release once `scripts\test.ps1` passes. Fit is built and tested only with that pinned toolchain; there is no separate MSRV policy (edition 2024 and let-chains need Rust 1.88 or newer).
- **Formatting**: `src-tauri/rustfmt.toml` keeps lines up to 200 columns; run `cargo fmt` before committing.
- **Node**: `.nvmrc` (the current LTS major) for the UI tests, `tsc` and the Tauri CLI.
- **Tauri**: core, CLI and plugins (dialog, updater, process) are on the current 2.x releases.
- **WebView2**: Fit uses the Evergreen WebView2 runtime that ships with Windows 10 and 11 and updates itself; the NSIS installer downloads the bootstrapper only if it is missing.

### Conventions

Commit and pull request titles follow [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/), versions follow [SemVer](https://semver.org/), and CHANGELOG.md stays [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). See CONTRIBUTING.md.

## Releases

`.github/workflows/release.yml` runs when a `v*` tag is pushed. It checks that the tag matches `version` in `tauri.conf.json`, builds with `tauri-apps/tauri-action` (Tauri CLI from `npm ci`), and creates a **draft** GitHub release with:

- `Fit Steam Importer_<version>_x64-setup.exe` (NSIS, per-user, no admin prompt) and `Fit Steam Importer_<version>_x64_en-US.msi`;
- the updater signatures (`.sig`) and `latest.json`, pointing the updater at the NSIS installer;
- release notes: the version's section from **CHANGELOG.md**, followed by a short install note (including the SmartScreen hint). The build stops if CHANGELOG.md has no section for the tag's version, so before tagging, move the **Unreleased** notes under a new `## [x.y.z] - date` heading and update the compare links at the bottom.

The installers are not Authenticode-signed, so SmartScreen warns on first run. Each installer gets a signed [build provenance attestation](https://docs.github.com/actions/security-for-github-actions/using-artifact-attestations); check one with `gh attestation verify <file> --repo eduvhc/fit-steam-importer`. Updates are signed separately with the updater key below.

### One-time setup: the updater signing key

The key pair was generated with `tauri signer generate` (no password). The private key lives outside the repo at `%USERPROFILE%\.tauri\fit-steam-importer.key`; only the public key is in `src-tauri/tauri.conf.json` under `plugins.updater.pubkey`. Never commit the private key. If it is lost, installed copies can no longer verify updates, and users have to install the next version by hand.

Add it to GitHub once:

1. Open the repository on GitHub, then **Settings > Secrets and variables > Actions > New repository secret**.
2. Name: `TAURI_SIGNING_PRIVATE_KEY`. Value: the full contents of `%USERPROFILE%\.tauri\fit-steam-importer.key`. To copy it without showing it, run `Get-Content -Raw "$env:USERPROFILE\.tauri\fit-steam-importer.key" | Set-Clipboard` and paste. Or, with the GitHub CLI: `Get-Content -Raw "$env:USERPROFILE\.tauri\fit-steam-importer.key" | gh secret set TAURI_SIGNING_PRIVATE_KEY --repo eduvhc/fit-steam-importer`.
3. The key has no password, so `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` is not needed. If you ever regenerate it with a password, add that as a second secret with this name; the workflow already passes it.

### Cutting a release

1. Move the **Unreleased** notes in CHANGELOG.md under the new version and date, and update the compare links at the bottom. Bump the version in both `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml` (for example `1.0.1`), then run `cargo update --workspace` in `src-tauri` so `Cargo.lock` picks up the new version (the tests run with `--locked` and fail until it does), and `scripts\test.ps1`.
2. Commit and push to `main`, and wait for CI to pass on that commit (`gh run watch <id> --exit-status`). Do not tag while it is red.
3. Tag and push the tag:

       git tag v1.0.1
       git push origin v1.0.1

4. When the Release workflow finishes, open **Releases** on GitHub, check the draft (installer, MSI, `.sig` files and `latest.json` are attached), edit the notes if you like, and click **Publish release** (or `gh release edit v1.0.1 --draft=false --latest`). Only a published release counts as `latest`, so installed copies see the update from that moment.

### Updates

Fit uses `tauri-plugin-updater` (with `tauri-plugin-process`) and reads `https://github.com/eduvhc/fit-steam-importer/releases/latest/download/latest.json`. The Rust side is `updates.rs` (`update_check`, `update_download`, `update_install`) and the UI is `ui/updates.js`. An update is an in-place swap, not a reinstall:

- About five seconds after start, at most once a day (the last check time is kept in `localStorage`), Fit checks quietly. **Settings > About & logs > Check for updates** checks now.
- When a newer version exists, one notification downloads it in the background and shows the progress quietly (**Downloading update · 42%**). The download is verified against the public key, then the notification says **Update ready** with **Restart to update**.
- Restart to update refuses while a job is running. Otherwise Fit remembers where you were (collection, open game, Settings page) and runs the NSIS installer in **quiet** update mode (`installMode: "quiet"`, `/UPDATE /R`): no wizard and no admin prompt (Fit installs per user under `%LOCALAPPDATA%\Fit Steam Importer`). It replaces the program files and relaunches Fit on the same page.
- A failed download or install shows one error notification with **Troubleshoot** and **Report problem**, and Fit keeps running the current version.
- User data is never in the install folder. Settings, collections, the Deck key and `deck_known_hosts`, the store cache, `debug.log` and `logs\crash.log` live in `%LOCALAPPDATA%\local.fit.steamimporter`; the Deck password lives in Windows Credential Manager; cover PNGs live in the games folder's `_covers`. The installer touches none of these (only an uninstall with **Delete app data** ticked removes the app data folder).

Why the whole signed installer (about 3.75 MB) and not only the exe: the Tauri updater installs only signed bundles (NSIS or MSI on Windows) and has no delta or exe-only format. Swapping the exe ourselves would mean our own signature check, replacing a running file and rollback, which the signed installer already does safely. At this size the download takes seconds, and quiet mode makes it look like a swap.

`scripts\update-e2e.ps1` tests it end to end on this PC. It builds 1.0.0 and 9.9.9 under a separate test name and identifier (own install folder, app data and single-instance lock), signs them with the local key, serves a fake `latest.json` from 127.0.0.1, installs 1.0.0 quietly and seeds user data. Then it drives the real notification (check, download with progress, Restart to update) over the WebView2 debugging port. It passes when Fit relaunches as 9.9.9 with the seeded files unchanged, then closes and uninstalls the test copy. It needs the private key, so it does not run in CI.

### Closing Fit

A close request always does one of two things. If nothing is running, or only a scan (which only reads), Fit closes at once; the background watchers are plain threads and end with the process. If a change to Steam, Vibepollo or the Deck is running, Fit asks once: **Close anyway** or **Keep open**. Further close requests while the question is open bring it to the front, and every held close is written to `debug.log` as `Close held: …`.

`scripts\close-fit.ps1` (used by `build.ps1`, `real-check.ps1` and `update-e2e.ps1`) posts one WM_CLOSE to Fit's main window, never to a dialog (where WM_CLOSE means Keep open), waits 20 seconds and, if Fit refused, prints the `Close held` reason. It never force-kills.

## Architecture

At 760 CSS pixels and below, `ui/shell/navigation.js` uses an overlay without writing the desktop sidebar preference. Keep its breakpoint aligned with `ui/shell/responsive.css`. Keyboard focus and selection styles live in `ui/shell/focus.css`. The library animates one viewport per navigation in `ui/shell/motion.js`. Panel transitions in `motion.css` and the viewport both honor reduced motion.

Desktop colours live in `ui/shell/theme.css`. The appearance script runs before the first paint. Library, game, navigation, transfer and settings styles live in their respective modules. The game header coordinates actions, while `ui/game/` handles tab navigation, connections and file operations. Browser tests exercise the theme switch, system changes, reload, keyboard navigation and compact windows.

The backend is the `fit` library in **src-tauri/src**; **main.rs** only chooses between the window and `--cli`.

- **lib.rs**: module list, the `Result` type, the `Text` trait (`.text()` turns any error into the plain message string every command returns), `blocking()` (runs a command off the UI thread), `now()`, single-instance focus and the Tauri builder with the command list.
- **state.rs**: `Backend` (the trait objects for Steam, web, Vibepollo, the Deck and the vault), `Game`, the `Running` state shared with the window, `BusyGuard` and progress.
- **jobs.rs**: scan, launch-test and import jobs (`run_job`, `apply_plan`) and waiting for Steam.
- **commands/**: every Tauri command, one file per area: **game** (one game's menu: open folder, launcher, rename, test, admin flag; the `GameRef` argument), **library** (snapshot, jobs, prompts, hero art, activity), **artwork** (picker and SteamGridDB), **settings** (settings, integrations, Steam restart, folders), **vibepollo**, **collections**, **deck** and **deck_setup**, **clients**, **uninstall**, **support** (troubleshooter, report) and **updates**. Each command is named `area_verb` (`deck_sync`, `library_snapshot`); each file exports its own `handler()`, and `commands::handler()` routes a call by the name's prefix. A test checks every command is listed and routed. **actions.rs** keeps the shared Steam shortcut edits.
- **Async rule**: the domain modules are synchronous (the CLI shares them) and use `reqwest::blocking`. A command that does disk, network or SSH work is `async` and runs that work through `crate::blocking` (Tauri's blocking pool); sync commands only do quick local work. A test enforces both (no `reqwest` in `commands/`, no async command without `blocking`). Deck and uninstall steps reach the window through one `Channel` it registers with `deck_watch_runs`; the live view stays on the `fit://delta` event. Failed sends are logged with `tracing`, not dropped.
- **Settings file**: `settings.json` carries `version` (`settings::VERSION`). `settings::migrate` brings older files up one step at a time (a file without `version` is 0); a test loads a version 0 file. `deckAuth`, `sort` and `collectionOrder` are enums; an unknown stored value falls back to its default instead of resetting the whole file.
- **App log**: `tracing` events from Fit's code (including every debug.log line and failed window sends) go to a daily `fit.<date>.log` in the logs folder next to crash.log, keeping a week. Report a problem attaches the newest one, redacted like the other logs.
- **Typed IPC**: `commands/bindings.rs` feeds every command, the event payloads (`Delta`, `PresenceChange`, `DeckReachable`, Deck step events) and the event names to tauri-specta (pinned `=2.0.0-rc.30`, specta `=2.0.0-rc.29`), which writes **ui/bindings.ts**. A Rust test fails when the file is out of date; rewrite it with `FIT_WRITE_BINDINGS=1 cargo test bindings`. Errors are `AppError` (`{ kind, message }`). The window still calls commands through `invoke` in **ui/common.js**; the bindings are for type checking: `jsconfig.json` turns on `checkJs` and `strict`, and `tsc --noEmit` runs in `scripts\test.ps1` (and so in CI). Every model file and most views are checked against the bindings; the 15 larger views that still start with `// @ts-nocheck` (library, settings, the game menu and header, collections, activity, artwork and a few dialogs) are not yet, and removing that line opts a file in.
- The snapshot and live status reach the window in camelCase (`deckOnline`, `steamRunning`), the names the store uses, so there is no field map in **ui/store.js**.
- Lints: edition 2024 with `clippy::pedantic` on (allowed exceptions are listed with a reason in Cargo.toml `[lints.clippy]`); `cargo clippy -- -D warnings` runs in the tests.
- Domain modules without Tauri: **steam**, **catalog**, **artwork**, **covers**, **vibepollo**, **clients**, **collections**, **deck** (shortcuts.vdf, collections and the SSH transport), **steps** (the Deck step tracker and friendly errors), **deck_copy** (the Send to Deck engine: plan, transfer, checksums, the copy's shortcut), **copies** (Send to Deck state, the background checks and the send thread), **activity**, **history**, **launch**, **settings**, **credentials**, **system** (traits) and **fakes** (test doubles).

The frontend in **ui** is plain ES modules. **common.js** holds `invoke`, `byId` and `gameKey`. **library.js** draws the sidebar, the grid and the game page, **game-header.js** the selected game's header, actions and availability steps, **game-menu.js** the right-click and split-button menus, **activity.js** notifications and the recent activity drawer, **settings.js** the Settings dialog, **status-card.js** its status cards, **settings-model.js** the pages, old page names, deep links and setting search, **deck-run.js** the Deck step panel, and the `*-model.js` files hold logic without DOM access so the tests can load it directly.

### Live updates

The backend owns the state and pushes changes; the window never re-fetches the library.

- **live.rs** runs a pump every 120 ms. It compares the current view with what the window last saw (`Differ`) and emits one `fit://delta` event with only the games that were added, changed or removed, the new order when it changed, the status (busy, progress, prompt, Deck reachability, Vibepollo app count) when it changed, and new Activity entries (or the whole list after it was cleared or trimmed). Each delta has a sequence number.
- On start the window calls `snapshot` once. That primes the differ and returns its sequence number, and deltas at or below it are ignored.
- Watchers replace timed rescans. The games folder, shortcuts.vdf, the Steam grid folder and Vibepollo's apps.json are fingerprinted every second; a change starts a scan once it has been quiet for 1.5 seconds (when **Rescan when the folder changes** is on). The Vibepollo app list is read every 30 seconds and a different list also starts a scan. The Steam Deck is probed with a TCP connect to port 22 every 15 seconds while it answers, backing off to 30, 60 and 120 seconds while it does not; the result is part of the status.
- **ui/store.js** is the client store: `reduce(state, delta)` is a pure reducer, and `optimistic(key, fields, action)` shows a change at once and puts the game back if the action fails (used by rename and the Steam Deck switch). **ui/live.js** loads the snapshot, applies deltas and paints at most once per frame.
- **library.js** keeps one DOM node per game, keyed by the game, and reuses it while the game is unchanged; lists are reconciled in place, so a changed game redraws only its own cover and row. Sections off screen are skipped by the browser (`content-visibility: auto`), and covers load lazily and decode off the main thread. A hidden Activity page is redrawn when it is opened.
- Any button that calls the backend shows a thin progress line at once until the call returns.
- **Refresh is soft.** **Scan now**, Ctrl+K → Scan the games folder, **F5** and **Ctrl+R** all start the same background scan; F5 and Ctrl+R never reload the page. While a scan runs the backend keeps showing the previous list (`Running.held`) and the title bar shows a thin moving line; when it ends the differ sends one delta with only the games that changed, so unchanged covers are not touched and scroll, focus, selection, search text, the open game page and open sheets stay as they were. A changed card that had focus gets it back. Covers are data URLs made from the image bytes, so a cover only reloads when its file changed. A scan that fails before it has read the games folder puts the old list back. A refresh adds no toast of its own; only changes and failures show up.

## Testing

Run every check with one command. It exits non-zero if anything fails:

    powershell -ExecutionPolicy Bypass -File scripts\test.ps1

It runs these steps:

- **cargo test**: unit tests in each module, the integration tests in **src-tauri/tests/backend.rs**, and the CLI tests in **src-tauri/tests/cli.rs**.
- **cargo clippy --all-targets -D warnings**: any lint fails the run.
- **node --test ui-tests/** (also `npm test`): tests for the frontend modules. **ui-tests/setup.js** stands in for the DOM and `window.__TAURI__`, records every `invoke` call and answers it from canned replies.
- **Screenshots and layout** (only when Playwright is installed in node_modules): **ui-tests/visual/shots.mjs** serves the ui folder with a mocked `window.__TAURI__` and captures the home view, a hovered cover with a very long name, a game page, Settings (Overview; Library, Streaming and Steam Deck with Advanced closed and open; About & logs; and the device sheet, at the first three sizes), Activity, the Deck step panel, the uninstall sheet, Fix all, the drop overlay and the command palette at 800×600, 1280×800, 1920×1080 and 2560×1440, plus an Undo notification at 1280×800 and, at 1280×800 and 1920×1080, a cover being dragged onto a collection, the Add to collection checklist and the collection menu (94 shots). At each size it fails if the page scrolls sideways, if text is clipped or spills out of a card, if a badge leaves its cover or covers the title on a cover without artwork, if a toast shown over Settings is not the topmost element, or if the drop overlay stays after the drag leaves, or if Ctrl+K → *bitrate* → Enter does not focus that setting. At 1280×800 it also checks that a removal asks nothing and offers Undo that calls `undo_removal`, and that Ctrl+K → typing → Enter opens a game and runs Troubleshoot from the keyboard alone, and that the Deck, SteamGridDB and games folder deep links open the right page. At every size, with the sidebar shown and hidden, it fails unless the search box's left edge is within 1 px of the first cover's (and the back link's on a game page), and it checks that search narrows the grid, Enter opens the first match, typing on a game page returns to the grid and Esc clears. At 1280×800 and 1920×1080 it drives collections with real mouse drags: the sidebar rows have icons and no lock glyph, a fully synced game has no badges, and placeholders carry their title; dragging a cover onto a collection highlights it and adds the game, with Undo; a Ctrl+click multi-select drag adds both games; inside the collection a cover dragged onto another reorders it, and one dragged out to the sidebar is removed (Undo puts it back); the right-click menu has Remove from and an Add to collection checklist with New collection…; the collection menu has a visible, labelled Delete collection that deletes with Undo; double-click renames and + New collection creates. At 1280×800 it also checks the soft refresh: F5 and Ctrl+R start a scan and a marker variable survives (no reload), the title bar shows the progress line, a refresh with no changes removes no cards (counted with a MutationObserver), a refresh with one changed game replaces only that card, and the scroll position and focus stay; and that the game page has no overflow button and **Remove…** lists the removals. Set `FIT_SHOTS_DIR` to choose where the PNGs go.
- **CLI smoke test**: runs the debug exe with `--cli status --json` against an empty data folder, and checks that an unknown command exits with code 2.

Everything outside the app goes through traits in **src-tauri/src/system.rs**: `Web` (HTTP), `Vault` (Credential Manager), `Processes` (tasklist and launching Steam), `SteamFinder` (registry), `Vibepollo` (the signed-in API) and `Deck` (SSH). **src-tauri/src/fakes.rs** has an in-memory fake for each one. The integration tests use these fakes with temporary folders, so they never touch the real Steam, Vibepollo, the Deck or saved credentials. The tests include:

- writing shortcuts.vdf back byte for byte;
- adding games and then removing them, which restores the original file exactly;
- refusing to write shortcuts while Steam is running;
- Add to both;
- cover checks, collections, the Deck sync plan, and Vibepollo clients;
- fixing one game's cover rewrites only that game's file and Vibepollo app, leaves a healthy cover alone, and fills the Steam capsule only when it is missing;
- the Deck step events on success, a timeout, an SSH agent refusal, a cancel between steps, a cancel after writing has started, and a dry run (`FakeDeck::fail_with` makes every Deck call fail with a given message).

**ui-tests/deck-run.test.js** covers the step panel: events, icons, durations, artwork progress, failure text and details, when Cancel is offered, and recent activity links.

**ui-tests/contrast.test.js** computes WCAG contrast from the colours in style.css and fails if body or secondary text drops below 4.5:1 on any dark surface.

**ui-tests/docs-links.test.js** checks that every link and image in README.md and docs/*.md points at a file that exists (and, for links to a heading, at a heading that exists), that every guide is in the README index, and that no private network address appears in the docs.

**ui-tests/icons.test.js** checks that no system entry in recent activity or a toast renders a cover, that every icon name maps to a bundled SVG with no scripts or links, and the device icons on the Streaming page.

**ui-tests/no-overflow.test.js** fails if any ⋯, overflow or split-arrow menu is left in the UI sources, checks that every former ⋯ action is still on the right-click menu and in Ctrl+K (game actions only where they apply), and that **Remove…** offers only the removals that apply. **src-tauri/tests/live.rs** also checks that a rescan in progress sends nothing and then sends only the changed game.

**ui-tests/collections.test.js** covers adding (only new games), removing, reordering inside a collection and the collection order, unique names for new and renamed collections, the right-click checklist (in, out, partly in), that Undo restores the saved list, that the saved list carries no members, and that **Delete collection** is a labelled text item whose red passes 4.5:1 contrast on the menu, normal and highlighted. The Rust tests check that old dynamic collections become ordinary ones once, with the games their rules matched, keep their sync settings and still load from old files.

**ui-tests/home-model.test.js** covers the status states, the availability steps, the badge order and that the badge stack always fits inside a cover, and the grid view, attention banner, search, a collection's own order, sort and empty states.

**src-tauri/tests/live.rs** checks the deltas: nothing for an unchanged view, one game for one change, adds and removals with the new order, status and Deck reachability, appended and reset history; that the folder watcher waits for a quiet change and sees new game folders and a changed shortcuts.vdf; that a changed Vibepollo app list is noticed; and the Deck probe against a local port, including the backoff.

**ui-tests/store.test.js** covers the reducer for every delta type, stale deltas and optimistic rollback. **ui-tests/live.test.js** counts invoke calls: after 51 pushed changes the window has called `snapshot` exactly once and painted only a few times.

The responsive checks exercise widths from 360 to 1280 CSS pixels, including both sides of the drawer breakpoint. They check focus, selection, keyboard navigation, rapid view changes, reduced motion and expanded settings. The performance test loads 5,000 games and 50 collections. It measures scrolling and the median of seven interactions after subtracting the idle two-frame wait. See `ui-tests/visual/perf.mjs` for the individual time limits.

**scripts\real-check.ps1** (optional) looks at the installed app with your real data. It closes Fit (gracefully, and gives up if Fit is busy), starts it once with WebView2 remote debugging on 127.0.0.1:9333 and automatic Deck sync turned off for that run, and connects Playwright to it (**ui-tests/visual/real-check.mjs**). It only navigates and takes screenshots of the home view, a game, every Settings page (each Advanced section also open) and the recent activity drawer; it clicks nothing that changes Steam, Vibepollo or the Deck. It reports page errors, clipped text and broken images, then restarts Fit normally without the debugging port. `-Out` sets the screenshot folder (default %TEMP%\fit-real-shots).

**scripts\deck-chaos.ps1 -Game "D:\Games\Some Game"** (optional) is a chaos run for Send to Deck on a real Steam Deck. The game must already have a copy there. It restarts Fit with the debugging port and automatic updates off, then breaks the copy on purpose (deleted, truncated and silently damaged files, junk, a dropped link, a power cut part, Stop, the game running, two runs at once, Fit closing mid copy) and checks that Fit notices, repairs, and ends with every file matching the PC by SHA-256. It changes files on the Deck, and restarts Fit normally at the end.

The fixtures are in **src-tauri/tests/fixtures** and are marked binary in .gitattributes.

If the app panics, it writes the message and a backtrace to **%LOCALAPPDATA%\local.fit.steamimporter\logs\crash.log**. When that file passes 512 KB it is rotated, and the three most recent older logs are kept.

## Screenshots

The pictures in **docs\media** are screenshots of the mocked UI with sample data. Refresh them by hand from **ui-tests\visual\out** after `scripts\test.ps1`. Screenshots of real data from **scripts\real-check.ps1** stay on your PC and are not published.

## Artwork picker

**Change artwork** on the game page, or **Manage artwork…** in the right-click menu, opens a picker modelled on the SteamGridDB Decky plugin. It is available for Steam games and for games already added to Steam.

- Tabs: **Capsule** (600×900), **Wide capsule** (920×430), **Hero**, **Logo** and **Icon**. The left column shows the current custom artwork, or "Steam default".
- **Steam** source, no account needed: Steam's library cache, the store's current assets (hashed URLs) and the classic CDN names for the game. Non-Steam games use their matched Steam store entry. Images that fail to load are hidden.
- **SteamGridDB** source: shown only when an API key is saved. Without a key the picker shows an info line, "Community artwork from SteamGridDB — add your free API key"; clicking it jumps to the key field in Settings → Library.
- Click a thumbnail and **Apply** (or double-click). **Upload local file** accepts PNG and JPEG. **Reset to default** deletes the custom file so Steam shows its own artwork again. On the Logo tab, **Logo position** pins the logo on the hero.
- Files are written to Steam's grid folder, `userdata/<account>/config/grid`, with Decky's names: `<id>p` (capsule), `<id>` (wide), `<id>_hero`, `<id>_logo`, `<id>_icon`, plus `<id>.json` for the logo position. `<id>` is the app ID for Steam games and the shortcut ID for non-Steam games. Only PNG/JPEG images that fit the slot's shape are accepted, and only Steam and SteamGridDB image hosts are downloaded from.
- A picked capsule also becomes the game's Vibepollo cover when **Send picked capsules to Vibepollo** is on, re-encoded to a 600×900 PNG under the size cap. Resetting the capsule sends Steam's default cover to Vibepollo.
- Steam shows grid changes after a restart. With **Restart Steam automatically** on, Fit restarts Steam when no game is running; otherwise the picker shows a **Restart Steam** button.
- For non-Steam shortcuts the icon is saved to the grid folder; the shortcut's own icon field in shortcuts.vdf is not changed.

## SteamGridDB

SteamGridDB is a free community artwork site. To get a key:

1. Go to steamgriddb.com and choose **Login** → **Login with Steam**.
2. Open your profile menu → **Preferences** → **API**.
3. Click **Generate API Key** and copy it.
4. In Fit, open Settings → Library → Artwork, paste the key and press **Save key**.

Fit checks the key with SteamGridDB before it saves it in Windows Credential Manager (**Fit Steam Importer/SteamGridDB**). It is never written to settings.json. **Test key** checks it again and **Remove key** deletes it. Games are found by Steam app ID (`/games/steam/{appid}`) or by name (`/search/autocomplete/{term}`), and the picker's search box picks another match. Filters map to the API's `styles`, `dimensions`, `types` (static/animated), `nsfw`, `humor` and `epilepsy` parameters.

## Vibepollo

Fit changes Vibepollo through its web API on this PC (https://localhost:47990), signed in with the web UI user name and password kept in Windows Credential Manager. Steam games launch through `steam://rungameid`, other games launch their executable directly, and games Vibepollo synced from Steam itself are never duplicated or removed. Fit's covers live in `_covers` in the games folder. For synced games, Vibepollo's own sync may put its cover back after a capsule pick; Activity says so when that happens.

## Steam Deck

Settings → Steam Deck puts every Vibepollo game into the Deck's own Steam library, each as a non-Steam shortcut that streams it with Moonlight.

- Fit connects with OpenSSH (`ssh.exe` on Windows) to `deck@steamdeck.local` by default, with a key from your SSH agent, the Deck password or Fit's own key (see [Signing in to the Deck](#signing-in-to-the-deck)).
- Shortcuts are compared without the fields Steam maintains itself (`sortas`, `LastPlayTime`), so a plan right after a sync is empty; those fields are kept when Fit rewrites a shortcut. Games the skip rules keep off the Deck are saved in `deck-skipped.json` and shown as excluded, so they never count as a waiting change.
- **Test connection** finds the Deck's signed-in Steam account (the newest `userdata/<id>/config/localconfig.vdf`) and the PC name Moonlight paired with (from Moonlight.conf in the `com.moonlight_stream.Moonlight` flatpak).
- **Sync now** adds one shortcut per Vibepollo app, except Desktop and Steam Big Picture. Each shortcut runs `/usr/bin/flatpak run com.moonlight_stream.Moonlight stream "<PC>" "<exact Vibepollo title>" --quit-after`, plus resolution, frame rate and bitrate when set; otherwise Moonlight's saved settings apply. Shortcut IDs come from the title, so artwork and collections survive re-syncs.
- Fit marks its shortcuts with `DevkitGameID = fit-steam-importer` and only ever changes or removes those. Shortcuts for games no longer in Vibepollo are removed, with their artwork.
- Artwork: the capsule, wide capsule, hero, logo and icon from the PC's Steam grid when you customised them, otherwise Steam's store artwork, otherwise Fit's Vibepollo cover. Files go to the Deck's `config/grid` under the shortcut ID.
- Collections: **PC · Steam** and **PC · Non-Steam** (names are configurable) are written to `config/cloudstorage/cloud-storage-namespace-1.json`, keeping your own collections, and the namespace version in `cloud-storage-namespaces.json` is raised.
- Before writing, Fit copies the Deck's shortcuts.vdf and both collection files to `~/.local/share/fit-steam-importer/backup` (one rolling copy). After writing it ends Steam with `pkill -KILL -x steam` so Steam cannot save its old library over the new files; Game Mode restarts Steam on its own. In Desktop Mode, start Steam again yourself.
- Steam may keep a newer copy of collections in its web cache (BoilR updates that leveldb too; Fit does not yet). If the collections do not appear, open Steam once in Desktop Mode and sync again.
- **Remove all from Deck** deletes Fit's shortcuts, their artwork and the two collections.
- **Test connection**, **Sync now** and **Remove all from Deck** open a live step panel. Each step shows its state (waiting ○, running ◌, done ✓, failed ✕, skipped –, cancelled ■), its duration and a **Details** section. The steps are: Connecting (address, key from the SSH agent), Reading the Deck's Steam state (user ID, shortcut count), Planning (games to add, update and remove, by name), Uploading artwork (n/total and bytes), Writing shortcuts.vdf, Writing collections, Restarting Steam on the Deck, and Verifying (Fit re-reads shortcuts.vdf and checks the counts). Test connection runs only the first two.
- A failed step says the likely cause in plain words, such as **Deck asleep or offline** for a timeout or **SSH key unavailable — unlock Bitwarden** when the agent refuses or the Deck answers "Permission denied (publickey)". The Deck's raw error is under **Details**.
- **Cancel** stops between steps, and between artwork files, never in the middle of a file write. Once shortcuts.vdf is being written, the run finishes on its own so the shortcuts and collections stay consistent, and the Cancel button is disabled.
- The last run is kept in `deck-run.json` in the app data folder. **Last run** on the Steam Deck card, and **View sync steps** on Steam Deck entries in recent activity, open it again after the panel is closed.
- The backend sends a `deck-run` Tauri event for the start, each step change and the end of a run. `deck_cancel` asks the run to stop and `deck_last_run` returns the last run.
- The history records each sync with added, updated and removed counts. Game pages show the Steam Deck step under Connections.

### Send to Deck

**copies.rs** coordinates jobs and saved state. **deck_copy.rs** handles shortcuts. Inside **deck_copy/**, **manifest.rs** compares the file lists, **remote.rs** handles SteamOS commands, and **transfer.rs** runs and verifies the copy.

- **Where it goes.** Each game goes to `~/Games/Fit/<folder name>` on the Deck. `deck-copies.json` in the app data folder keeps which games should have a copy (key → folder name), so the intent survives restarts. Live state lives in `Running.copies` and reaches the window as `Game.deck_copy` (`CopyState`: state, total, pending, done, free, note) through the normal delta pump.
- **Plan.** Fit lists the PC folder and the Deck folder (one `find -printf '%P\0%s\0%T@\0'`, NUL separated, so any file name works) as path → size and modification time, equal within 2 seconds. `plan()` returns the small files to send, the big files with the offset to resume from, the files to delete and the bytes to send. `check_space` refuses before writing anything when the Deck would drop below 1 GB free.
- **Transfer.** All traffic is one `ssh.exe` stream per batch (`Connection::stream`) with a 1 MB buffer, `aes128-gcm`, no SSH compression and keepalives, so the WiFi is the limit. Files under 32 MB go together as one tar stream (`tar -x` on the Deck); a cut entry lands short and is sent again next time. Bigger files go one at a time to `<file>.fit-part`, which is `truncate`d to the resume offset, appended with `cat`, checked for size, given its time and only then renamed over the file, so the Deck never sees half a file. A resume starts 64 MB before the end of the part, in case a power cut lost data the Deck had not written yet. Deletes go as a NUL list through `xargs -0 rm`.
- **Checksums.** While bytes go out, Fit hashes them (SHA-256) on the PC, so the PC side is ready when the last byte is sent; the part already on the Deck is hashed from the PC copy at disk speed. The Deck hashes the sent files with `sha256sum -z`. Files that differ are deleted on the Deck and sent once more; a second mismatch is an error. **Verify** (`deck_copy_verify`) hashes every file on both sides. Sending and checking times are logged as `Send to Deck: sent and checked`.
- **Compression.** lz4 and zstd were measured on a real Deck: game data is mostly packed already, and lz4 gave 11.6 to 12.3 MB/s against 12.0 to 12.1 MB/s plain on Hades, so the stream is not compressed.
- **Tiles.** `deck-copies.json` keeps, per game key, the folder name, the title and `launch` (Exe, StartDir, LaunchOptions), which is set only while every file is on the Deck (after a send, or when a check finds the copy complete; files 1.1.0 wrote as plain names still load). `deck_copy::tiles` is the one place that decides the Deck's tiles, as a pure function with tests. With **Copied games on the Deck** on **One tile per game** (`deckCopyTile: "one"`, the default), a complete copy takes over the game's streaming tile (`DevkitGameID = fit-steam-importer`, app ID from the title): Exe, StartDir and LaunchOptions point at the copy and Proton is on, while artwork, collections and play time stay. The Deck sync gets the same launches through `Config.local`, so it keeps them. When the copy stops being complete, the tile gets Moonlight's command back and Proton is turned off (`uncompat`). A game that does not stream, and every copy on **A tile for each** (`"separate"`), gets its own tile (`DevkitGameID = fit-steam-importer-copy`, app ID `crc32("<quoted exe>" + title) | 0x80000000`) in **On the Deck**, with the streaming tile's artwork. Copy tiles of games no longer kept are removed. `copies::retile` applies this after a send, on Remove (before the files go, so no tile points at a missing folder), when a check changes a copy's completeness, once per start and when the setting changes. Steam on the Deck is restarted only when no game runs.
- **Keeping the Deck awake.** `deck_copy::keep_awake_script` starts the user unit `fit-copying` (`systemd-run --user`, because logind refuses a sleep lock from a plain SSH session) running `systemd-inhibit --what=sleep:idle --mode=block`. The unit watches for processes working in `Games/Fit/` (pattern `[G]ames/Fit/`, so it never matches itself) and exits two minutes after the last one, so the lock never outlives the copy.
- **Interrupted runs.** Every step is saved before the Deck changes, so the next check rebuilds the state. Before a playable copy's files change, `send_one` saves `updating: true` and clears `launch`, so the tile streams until the update finishes; `check` never sets `launch` while `updating` is set (`playable`). A pending removal is recorded in `deck-removal.json`. Recovery only removes that folder once it is unused and the game has stopped. Files on the Deck are written to `<file>.fit-tmp` and renamed; big files resume from `.fit-part`.
- **Safety rules.** A copy never runs while its game runs on the Deck: `ps` is matched with `grep -F` against the app ID in Steam's launch line and against the copy's folder (with `/` or `\`, as Proton shows it); the patterns go in on standard input so the check never matches itself. Deck sync and Send to Deck share `steps::Active`, so only one Deck job runs at a time, and **Stop** uses the same cancel flag as the step panel. A background check never writes state while a send runs.
- **Background checks.** The live Deck thread calls `copies::check` every 30 seconds while the Deck answers (three times less often while Fit is hidden). One listing covers every copy; a copy that is behind shows **Not copied yet**, **Not fully copied yet** or **Changed on the PC**, and is sent again automatically when **Sync the Deck automatically** is on. `FIT_NO_AUTO_SYNC=1` turns that off for a run.
- **Tests.** `deck_copy` has unit tests on a fake Deck that can drop the link after any number of bytes: fresh copy, a dropped link resumes the big file, a power-cut part, a cut small file, changes and deletes on the PC, a damaged file caught by its checksum, a full Deck, cancel, odd file names and the running check. **scripts\deck-chaos.ps1** runs ten scenarios against a real Deck (see [Testing](#testing)).

### Signing in to the Deck

`deck_ssh.rs` runs OpenSSH (`ssh.exe`) for every Deck command. **Settings → Steam Deck → Set up connection** chooses how it signs in (`deckAuth`):

- `agent` (default): a key from the SSH agent, with `BatchMode=yes`.
- `password`: the password lives in the system credential store (`Fit Steam Importer/Deck`). OpenSSH gets `SSH_ASKPASS` pointing at Fit itself with `SSH_ASKPASS_REQUIRE=force` and `FIT_ASKPASS=<credential name>`; Fit, started that way, prints the password to ssh and exits (`main.rs`). The password is never on a command line, in a setting, a file or the log, and askpass never answers a host-key question.
- `key`: Fit's own ed25519 key (`deck_ed25519` in the app data folder, made with `ssh-keygen`). **Use a key instead** installs the public key with the password once (idempotent, like `ssh-copy-id`), checks that the key signs in, then switches to it.

Host keys are trusted on first use (`StrictHostKeyChecking=accept-new`) in Fit's own `deck_known_hosts`. A changed key fails with a plain message; **Trust the new key** removes the old entry with `ssh-keygen -R`. `explain()` turns ssh errors into one sentence (not found, refused, wrong password, key not accepted, host key changed, timeout) and `steps::friendly` gives each a title and a hint.

`src-tauri/tests/ssh.rs` starts an in-process SSH server (russh) on 127.0.0.1 that runs each command with Git's bash in a temporary home folder, then drives the real `ssh.exe` and askpass against it: password and key sign-in, a wrong or missing password, Use a key instead, a changed host key and Trust the new key, a silent port (timeout), a closed port, an unknown name, and a full Deck sync followed by an empty plan. The tests skip themselves when `ssh.exe` or Git's bash is missing; the CI runner has both. Test passwords go into temporary Credential Manager entries that are removed afterwards.

## Collections

Non-Steam games and Steam games are automatic groups in the sidebar, marked with a small lock: they fill themselves and can't be edited. Your own collections appear under **Collections** and hold exactly the games you put in them.

- **Create:** click **+ New collection** at the end of the sidebar, type a name and press Enter (Esc cancels). **New collection** in Ctrl+K and **Add to collection ▸ New collection…** on a game's right-click menu do the same; the second one also puts the selected games in it.
- **Add:** drag covers from the grid onto a collection in the sidebar. Select several first with Ctrl+click or Shift+click to drag them together. While you drag, every collection is outlined and the one under the pointer lights up with **+ Add here**. A toast says how many were added and offers **Undo**. Without a mouse: right-click a cover (or Shift+F10 / the Menu key), open **Add to collection ▸** and tick a collection; ticks show where the selected games already are (– means some of them).
- **Open:** click a collection to show its games in the grid. A collection keeps its own order: drag a cover onto another to move it in front of it.
- **Remove:** drag covers out of the grid and drop them anywhere outside it, press Delete, or choose **Remove from …** on the right-click menu. Each offers **Undo**.
- **Rename:** double-click the name in the sidebar (or focus it and press F2), type, then Enter.
- **Settings:** right-click a collection in the sidebar (or Shift+F10 / the Menu key on it) for **Rename**, **Sync to Steam (PC)**, **Sync to Steam Deck** and **Delete collection**, a red labelled item. Deleting offers **Undo**.
- Drag collections up and down in the sidebar to reorder them.
- **Sync to Steam (PC)** writes the collection to Steam's collection file on this PC (`userdata/<id>/config/cloudstorage/cloud-storage-namespace-1.json`, with a `.pre-fit.bak` copy). Use **Settings → Library → Advanced → Collections on Steam (PC) → Sync now**. Steam must be closed, or idle with **Restart Steam automatically** on.
- **Sync to Steam Deck** writes the collection on the next Deck sync.
- Collections you made in Steam yourself are never changed. A collection you delete, or stop syncing, is removed from Steam on the next sync.
- Older versions had rule-based "dynamic" collections. The first time this version loads collections.json, each one becomes an ordinary collection holding the games its rules matched at that moment (for example **Tactical & Mil-sim** keeps its games and sync settings), and the rules are dropped from the file. Old files load as before.
- Genres and store types are still read from the Steam store and cached in `meta.json`; Fit uses the store type to keep non-games such as OBS Studio off the Deck.

### Deck exclusions

Desktop, Steam Big Picture, Remote Input and Remote Monitor are never synced to the Deck. Neither is any app that Steam does not list as a game (for example OBS Studio). To keep a single game off the Deck, turn off **Sync to Steam Deck** on its page or choose **Don't sync to Deck** from its right-click menu. Excluded items are removed from the Deck on the next sync. **Settings → Steam Deck → Advanced → Excluded apps** lists everything excluded, with a **Restore** button for each. **Kind collections on the Deck** turns the "PC · Steam" and "PC · Non-Steam" collections on or off.

## Moonlight box-art cache

Moonlight keeps box art it has already downloaded for each app and does not fetch it again on its own. If a client still shows an old cover after Fit changes it, clear that client's box-art cache or remove and re-add this PC in Moonlight. Fit repeats this note after a cover fix.

## Icon credits

System things (Steam, the Deck, Vibepollo, Moonlight, collections, covers, settings, devices) use the SVG icons in **ui/icons**, drawn through **ui/icons.js** as tinted glyphs about 32 px across. Games always use their own covers. Comments, editor metadata and unused namespaces were removed from the files; the shapes are unchanged except where noted.

| Icon | Source | License |
| --- | --- | --- |
| steam.svg, steamdeck.svg | [Simple Icons](https://simpleicons.org) | CC0 1.0 |
| stream-host.svg (Vibepollo, the streaming host) | Drawn for Fit: Fluent "Desktop" with broadcast waves in the Fluent "Live" style, 20 px grid, 1 px strokes | MIT |
| stream-client.svg (Moonlight, the streaming client) | Drawn for Fit: Fluent "Games" with its buttons replaced by a play triangle in the Fluent "Play" style | MIT |
| fluent-*.svg (title bar, sidebar, menus, sheets, status cards, devices) | [Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons), Regular 20 px | MIT |

Steam and Steam Deck are trademarks of Valve Corporation; the marks are used only to label those integrations. Every bundled icon is MIT or CC0; no GPL artwork ships with Fit.

Fit's own app icon is an original mark: a white F beside a blue arrow dropping into a shelf, on a navy rounded square. The master is **ui/icons/app.svg**. `node scripts/make-icons.mjs` renders it with Playwright's Chromium into **src-tauri/icons** (icon.ico with 16 to 256 px, 32x32.png, 128x128.png, 128x128@2x.png, icon.png) and **ui/assets/app.png** for the title bar. The exe, window and taskbar use icon.ico.

## README screenshots

Run `npm run readme-shots` to capture the current UI with Playwright. The README shows `docs/media/hero.png` in dark mode and `docs/media/features/library.png` in light mode. The other captures in `docs/media/features/` also illustrate the user guides.

The script uses a sample account, folders, collections and Deck. It caches the public Steam covers and banner in `fit-readme-art` under the system temp directory. For an offline preview, `npm run readme-shots:sample` overwrites the same PNGs with fictional games and built in artwork. Run the default command again before publishing.

On Windows, run `.\scripts\readme-gif.ps1` in PowerShell 7 to regenerate the PNGs and `docs/media/send-to-deck.gif`. The script records simulated progress events from the Connections panel and uses the Windows GIF encoder. No real device or game files are involved.
