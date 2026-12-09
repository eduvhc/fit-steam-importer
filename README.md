<p align="center">
  <img src="ui/icons/app.svg" width="96" alt="Fit Steam Importer icon">
</p>

<h1 align="center">Fit Steam Importer</h1>

<p align="center"><strong>Your games. On Steam, streaming and the Deck.</strong><br>
Fit adds the PC games in your games folder to Steam, sets them up for streaming, and puts them on your Steam Deck, with covers, from one window.</p>

<p align="center">
  <img alt="Windows" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-backend-B7410E?logo=rust&logoColor=white">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white">
</p>

<p align="center">
  <img src="docs/media/hero.png" width="960" alt="Fit's library: game covers in a grid, with the sidebar, search and the Steam Deck status in the title bar">
</p>

<p align="center"><a href="docs/media/demo.gif">Watch a short tour (GIF)</a> · <a href="docs/media/demo.mp4">full-quality video (MP4)</a></p>

## Download

Get the latest installer from [Releases](https://github.com/eduvhc/fit-steam-importer/releases/latest): download `Fit.Steam.Importer_<version>_x64-setup.exe` and run it (Windows 10 or 11, no admin rights needed). An MSI is attached too.

The installer is not Authenticode-signed, so Windows SmartScreen may show "Windows protected your PC". Click **More info**, then **Run anyway**. Fit then keeps itself up to date: when a new version is out, it shows a small **Update available** notice, and updates are verified with a signing key before they install.

## Why Fit

Games from other stores, launchers or plain folders don't show up in Steam, in your streaming app or on the Deck unless you add them by hand, hunt for artwork and keep three places in step. Fit does that for you, and shows at a glance what is still missing.

## Features

**One library for everything.**
Your Steam games and every other game on your PC sit in one grid of covers, and only games that need something carry a badge.

<img src="docs/media/features/library.png" width="800" alt="The library grid">

**Stream to your TV and Deck.**
One click adds a game to Vibepollo, so you can play it anywhere with Moonlight.

<img src="docs/media/features/streaming.png" width="800" alt="A game page showing where the game is available">

**Steam Deck sync you can watch.**
Fit puts your PC games into the Deck's own library and shows every step, with a plain reason if one fails.

<img src="docs/media/features/deck.png" width="800" alt="The Steam Deck sync steps">

**Fix all in one go.**
When something is missing, one button repairs covers, sets up streaming and updates the Deck, one visible step at a time.

<img src="docs/media/features/fix-all.png" width="800" alt="Fix all working through its list">

**Collections by drag and drop.**
Drag covers onto a collection to group them, and send the collection to Steam or the Deck if you like.

<img src="docs/media/features/collections.png" width="800" alt="A cover being dragged onto a collection">

**Everything from the keyboard with Ctrl+K.**
Type a few letters to open any game, run any action or jump to any setting.

<img src="docs/media/features/palette.png" width="800" alt="The command palette">

**Uninstall without surprises.**
Fit lists exactly what will go and how big it is, sends the folder to the Recycle Bin, and never touches your saves unless you ask.

<img src="docs/media/features/uninstall.png" width="800" alt="The uninstall preview">

**Live updates.**
Fit watches your games folder, Steam and the Deck, so changes show up on their own, and recent activity tells you what happened.

<img src="docs/media/features/live.png" width="800" alt="Recent activity">

## Documentation

- [Getting started](docs/getting-started.md): install Fit and add your first games.
- [Streaming to your TV and Deck](docs/streaming.md): set up Vibepollo and Moonlight.
- [Steam Deck](docs/steam-deck.md): connect the Deck and sync your games.
- [Collections](docs/collections.md): group your games with drag and drop.
- [Troubleshooting](docs/troubleshooting.md): Fix all, covers, Undo and safe uninstall.
- [FAQ](docs/faq.md): short answers to common questions.
- [For developers](docs/developers.md): architecture, every setting, the command line, tests and the build.

## Credits

| Icons | Source | License |
| --- | --- | --- |
| Title bar, sidebar, menus, sheets, status cards and devices | [Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons) | MIT |
| Steam and Steam Deck | [Simple Icons](https://simpleicons.org) | CC0 1.0 |
| Vibepollo | Apollo's web UI logo, [ClassicOldSong/Apollo](https://github.com/ClassicOldSong/Apollo) | GPL-3.0 |
| Moonlight | [moonlight-stream/moonlight-qt](https://github.com/moonlight-stream/moonlight-qt), redrawn in one colour | GPL-3.0 |

Details are in [For developers](docs/developers.md#icon-credits).

## Trademarks

Steam and Steam Deck are trademarks of Valve Corporation. Fit is not affiliated with or endorsed by Valve. Vibepollo, Sunshine, Apollo, Moonlight and SteamGridDB belong to their respective owners. Game covers in the screenshots and video belong to their publishers and are shown only to illustrate the app.
