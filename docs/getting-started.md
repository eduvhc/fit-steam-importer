# Getting started

Fit puts the PC games you already have into Steam, into your streaming app and onto your Steam Deck. This guide takes you from nothing to a working library in about ten minutes.

![The library](media/features/library.png)

The installer instructions below are for Windows. For experimental Linux and macOS builds, see [Desktop builds](developers.md#desktop-builds). The default games folder on those systems is `~/Games`.

## Browse the library

Choose **Settings → Overview → Appearance** to follow your system or pick **Light** or **Dark**. Fit remembers the appearance, sidebar and library view on this device.

In a narrow window, the sidebar button opens collections over the library. Pick a collection or press Escape to close it. Widening the window restores your desktop layout. Use the arrow keys to move between games. A check mark shows a selection, while a ring shows where the keyboard will act. Press Enter to open a game and Escape to return. To skip transitions, enable reduced motion in your operating system.

Use the grid and list buttons to change the library view. Open a game and choose a tab.

- **Connections** shows Steam, streaming and Steam Deck status. Expand a row to see its actions. Use **Send to Deck** here for supported games.
- **Files & artwork** shows the location. Choose **Copy** or **Open folder**. You can also change the cover or review removal options here.
- **History** shows recent changes for this game.

Right-click a game and choose **Copy path** to copy the executable path or, if unavailable, the folder.

## What you need

- A Windows 10 or 11 PC with Steam installed and signed in.
- A folder with your games in it, one folder per game. By default Fit looks in `D:\Games`.
- Optional: [Vibepollo](streaming.md), if you want to stream games to a TV, phone or Steam Deck.
- Optional: a Steam Deck on the same network, if you want games to show up there.

## Install Fit

1. Open [Releases](https://github.com/eduvhc/fit-steam-importer/releases/latest) and download `Fit.Steam.Importer_<version>_x64-setup.exe`.
2. Run it. The installer is not code-signed, so Windows SmartScreen may say it protected your PC: click **More info**, then **Run anyway**. It installs for your account only and needs no admin rights.
3. Start **Fit Steam Importer** from the Start menu.

Fit checks for updates once a day and shows a small **Update available** notice with **Restart to update**. You can also check in **Settings > About & logs**.

### Or build from source

1. Install [Rust](https://rustup.rs) and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).
2. Open PowerShell in the Fit folder and run:

       powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Install

3. Fit is copied to `D:\Games\Fit Steam Importer.exe` and starts by itself.

## First start

When Fit opens for the first time, it checks what it needs. If something is missing, it opens **Troubleshoot**, with one button to fix each problem. **Settings → Overview** shows the same things as cards:

1. **Steam found.** Fit finds Steam on its own. If not, make sure Steam is installed and you have signed in once.
2. **Games folder.** Click **Choose** if your games are somewhere other than `D:\Games`.
3. **Vibepollo signed in** (optional). See [Streaming](streaming.md).
4. **SteamGridDB key** (optional). A free key gives you better covers. See [the FAQ](faq.md#how-do-i-get-better-covers).
5. **Deck connected** (optional). See [Steam Deck](steam-deck.md).

You can run the checks again any time from **Settings → About & logs → Troubleshoot**, or type *troubleshoot* in the search box.

## Add your first game

1. Find the game in the grid. Games that are not in Steam yet have a **Not in Steam** badge.
2. Click the cover to open the game page.
3. Choose the suggested action, such as **Add to Steam**.
4. If Fit is not sure which program starts the game, it asks you to pick it. If it wants to check the game really starts, it runs a **Test launch**: wait for the main menu, then confirm.

When a game is set up everywhere it has no badges at all. Hover it to see **Ready everywhere**.

## Add many games at once

When several games need something, a slim **Needs attention** banner appears at the top. Click **Fix all** and Fit works through the list, one visible step at a time. See [Fix all](troubleshooting.md#fix-all).

## Find your way around

- **Search** sits in the title bar. Start typing anywhere in the grid. Press **Enter** to open the first match and **Esc** to clear.
- **Ctrl+K** opens the command palette. Type part of a game, an action or a setting.
- The **sidebar** lists all games, non-Steam games, Steam games and your [collections](collections.md).
- The **Activity** button opens recent activity. A red dot means something went wrong.
- **Settings**, **Activity** and **Steam Deck** sit at the bottom of the sidebar. Collapse it to move them to the title bar.

Next: [Streaming to your TV and Deck](streaming.md).
