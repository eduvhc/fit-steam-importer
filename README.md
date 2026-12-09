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
Fit puts your PC games into the Deck's own library and shows every step, with a plain reason if one fails. For easy SSH, use [SSH Toggle for Decky](https://github.com/eduvhc/decky-ssh-toggle).

<img src="docs/media/features/deck.png" width="800" alt="The Steam Deck sync steps">

**Fix all in one go.**
When something is missing, one button repairs covers, sets up streaming and updates the Deck, one visible step at a time.

<img src="docs/media/features/fix-all.png" width="800" alt="Fix all working through its list">

**Collections by drag and drop.**
Drag covers onto a collection to group them, and send the collection to Steam or the Deck if you like.

<img src="docs/media/features/collections.png" width="800" alt="A collection with its games">

**Search games and settings in one box.**
Type in the title bar to find a game or a setting, or press Ctrl+K to run any action from the keyboard.

<img src="docs/media/features/palette.png" width="800" alt="The command palette">

**Uninstall without surprises.**
Fit lists exactly what will go and how big it is, sends the folder to the Recycle Bin, and never touches your saves unless you ask.

<img src="docs/media/features/uninstall.png" width="800" alt="The uninstall preview">

**Live status.**
Fit watches your games folder, Steam, Vibepollo, the network and the Deck. The Deck icon in the title bar turns green when the Deck is on the network, and a short note tells you when something comes or goes, once.

<img src="docs/media/features/live.png" width="800" alt="Recent activity">

**Easy Deck sign-in.**
Sign in with the Deck password (kept only in Windows Credential Manager) or let Fit set up its own key. **Set up connection** walks you through it, finds the Deck and tells you when its key changes.

**When something goes wrong.**
Every error says what happened in plain words, with **Troubleshoot** and **Report problem** next to it. The troubleshooter checks Steam, streaming, the network and the Deck, and fixes what it safely can. A report shows exactly what would be shared, with private details removed, and you send it yourself.

**Updates itself.**
Fit checks for a new version once a day and updates with one click.

## Documentation

- [Changelog](CHANGELOG.md): what changed in each version.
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
| Streaming host (Vibepollo) and client (Moonlight) | Drawn for Fit from Fluent UI System Icons shapes (Desktop with broadcast waves, Games with a play triangle) | MIT |

Details are in [For developers](docs/developers.md#icon-credits).

## Trademarks

Steam and Steam Deck are trademarks of Valve Corporation. Fit is not affiliated with or endorsed by Valve. Vibepollo, Sunshine, Apollo, Moonlight and SteamGridDB belong to their respective owners. Game art in the screenshots belongs to its publishers and is shown only to illustrate the app; the account, paths, collections and Deck in them are sample data.

## License

Fit is released under the [MIT License](LICENSE). All bundled icons are MIT (Fluent UI System Icons and Fit's own) or CC0 (Simple Icons).
