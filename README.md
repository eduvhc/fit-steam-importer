<p align="center">
  <img src="ui/icons/app.svg" width="96" alt="Fit Steam Importer icon">
</p>

<h1 align="center">Fit Steam Importer</h1>

<p align="center"><strong>Add a game once. Play it everywhere.</strong><br>
Drop a game in your folder and open Fit. It shows up in Steam, on your TV and on your Steam Deck, covers included.<br>
Then close Fit and go play.</p>

<p align="center">
  <img alt="Windows" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-backend-B7410E?logo=rust&logoColor=white">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white">
</p>

<p align="center">
  <img src="docs/media/hero.png" width="960" alt="Fit's library: game covers in a grid, with the sidebar, search and the Steam Deck status in the title bar">
</p>

## How Fit compares

There are great open source tools around this problem, and you might already use one. Fit isn't competing with anyone, and it's not trying to replace any of them. It does one small job and then gets out of your way.

Here's how I use it myself. I only open Fit when I add new games. I drop the game in my folder, open Fit, it puts the game in Steam, sets up streaming and sends it to my Deck, and I close it. Then I forget it exists until the next game. That's the whole idea.

You probably already have a setup you like, and you put time into it. Fit respects that. It isn't a launcher, you don't play from it and it doesn't sit in your tray. Your games keep launching from Steam, from [Moonlight](https://github.com/moonlight-stream/moonlight-qt) or from the Deck exactly the way you're used to. Fit just saves you the boring part, so you get more time actually playing.

It's also not tied to one place. Fit starts from a plain folder of games, so it doesn't care which store or launcher a game came from. Steam, your streaming host and the Deck are just three places it keeps in step. So it isn't really comparable to a full library app like [Playnite](https://github.com/JosefNemec/Playnite) or to a plugin that lives on the Deck. It sits next to them.

So take the table below with a grain of salt. Some of these comparisons honestly don't make much sense, because these tools solve different problems. A plugin like [SteamGridDB for Decky](https://github.com/SteamGridDB/decky-steamgriddb) changes artwork right on the Deck, while Fit sends whole games there from your PC. You can happily use both. There are also Decky plugins that bring whole libraries and launchers to the Deck itself. [Junk Store](https://github.com/ebenbruyns/junkstore) lets you browse and play your Epic and GOG games right in Game Mode, and [NonSteamLaunchers](https://github.com/moraroy/NonSteamLaunchersDecky) installs launchers like Epic, GOG, EA and Battle.net on the Deck and adds their games to Steam. [Unifideck](https://github.com/mubaraknumann/unifideck) goes even further and brings Steam, Epic, GOG, Amazon, Ubisoft and Xbox Cloud games together into one library on the Deck. Those are great if you want everything installed on the Deck. Fit is for games that live on your PC, and you either stream them or send them over with Send to Deck. The table is just here to help you see where each one fits.

| | Fit | [Playnite](https://github.com/JosefNemec/Playnite) | [Steam ROM Manager](https://github.com/SteamGridDB/steam-rom-manager) | [BoilR](https://github.com/PhilipK/BoilR) | [Heroic](https://github.com/Heroic-Games-Launcher/HeroicGamesLauncher) | [Decky](https://github.com/SteamDeckHomebrew/decky-loader) plugins |
| --- | --- | --- | --- | --- | --- | --- |
| What it is | A sync tool you open when you need it | A full launcher and library | Adds shortcuts and art to Steam | Brings other launchers into Steam | A launcher for Epic, GOG and Amazon | Small addons inside Steam on the Deck |
| Runs on | Windows | Windows | Windows, Linux, macOS | Windows, Linux, macOS | Windows, Linux, macOS | Steam Deck |
| Stays open while you play | ❌ | ✅ You play from it | ❌ | ❌ | ✅ It launches the games | ✅ It lives in Steam |
| Works from a plain games folder | ✅ | ✅ | ✅ With parsers you set up | ❌ It reads launchers | ❌ | ❌ |
| Imports from stores and launchers | ❌ | ✅ Lots of library plugins | Some, through parsers | ✅ That's its main job | Its own stores | ❌ |
| Adds games to Steam on the PC | ✅ | Not its goal | ✅ | ✅ | ✅ | ❌ |
| Sets up streaming (Vibepollo) | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| Puts PC games on the Deck from the PC | ✅ Over SSH | ❌ | You run it on the Deck too | You run it on the Deck too | You run it on the Deck too | It runs on the Deck |
| Covers and artwork | Steam cache, Steam CDN, SteamGridDB | Very rich metadata plugins | SteamGridDB | SteamGridDB | Store art | Depends on the plugin |
| Metadata, themes, playtime | ❌ | ✅ The best of the bunch | ❌ | ❌ | Some | Depends on the plugin |
| Maturity | Young, one maintainer | Years, huge community | Years, big community | Mature | Big community | Big community |

Fit pairs well with our own Decky plugin, [SSH Toggle for Decky](https://github.com/eduvhc/decky-ssh-toggle). It turns SSH on the Deck on and off from the Quick Access menu, so you never need a terminal to get Fit and the Deck talking.

### Where Fit falls short

Be honest with yourself before you pick it. Fit only runs on Windows. It doesn't import your Epic, GOG or Xbox libraries, it only knows the games folder and Steam. It has no ratings, descriptions, themes or playtime stats, Playnite wins there easily. Streaming support is built around Vibepollo, so if you use something else you lose that part. Syncing the Deck needs SSH turned on, which takes a minute the first time ([SSH Toggle for Decky](https://github.com/eduvhc/decky-ssh-toggle) makes it easier). And it's a young project with one maintainer and an installer that isn't code signed yet, so Windows will warn you the first time.

If any of that is a deal breaker, the tools above are excellent and you should use them.

### How it works

Fit is a small Rust app built with [Tauri 2](https://github.com/tauri-apps/tauri), with a plain JavaScript interface and no framework. It uses the WebView2 that is already part of Windows, so the installer stays tiny. Updates come through the Tauri updater and are checked against a signing key before they install.

When you add a game, Fit writes a shortcut into Steam's own shortcuts.vdf, the binary file Steam keeps for games that aren't from its store. Each shortcut gets a stable app ID, so the artwork lands in Steam's grid folder under the right name and survives a rescan. Covers come from Steam's local cache first, then the Steam CDN, then [SteamGridDB](https://www.steamgriddb.com) if you give Fit a key. Every image is checked, so grey placeholders and wrong shapes never get through. Covers are saved as 600x900 PNG files under 1 MB, which is what Steam and Moonlight show best.

For streaming, Fit talks to the web API of [Vibepollo](https://github.com/Nonary/Vibepollo) on your own PC, the same one Vibepollo's web page uses. That means no admin prompt and no service restart.

For the Deck, Fit connects over SSH, reads what's already there, plans the changes and only then writes the shortcuts, artwork and collections into the Deck's Steam. Before it touches anything it asks the Deck whether a game is running, and if one is it waits and tries again later. Steam on the Deck is only restarted when nothing is playing.

Send to Deck streams the game folder over the same SSH link, with a fast cipher and no compression, so the WiFi is the only limit. Small files travel together in one tar stream and big ones on their own into a part file that is renamed only once it is complete, so the Deck never sees half a file. Fit compares sizes and times on both sides, so it sends only what changed and a copy that stopped half way resumes from where it was. When it resumes a big file it sends the last few megabytes again too, in case the Deck lost power before it saved them. Every file it sends is then checked with a SHA-256 checksum on both sides, worked out on the PC while the bytes go out, and anything that didn't arrive intact is sent again. It checks the free space before writing anything, turns on Proton for the game and waits while that game is running on the Deck.

Before Fit removes anything it keeps a copy, so Undo puts things back exactly as they were. Passwords stay in Windows Credential Manager and never touch a file. When you close the window, Fit is gone. Nothing keeps running in the background.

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

**Send to Deck.**
Want to play without the PC? Send a game from your games folder to the Deck and it plays right there, with Proton. Fit checks the free space first, only sends what changed, and keeps the copy up to date whenever the game changes on your PC. If the WiFi drops, the Deck sleeps or you close Fit, nothing is lost and it picks up where it stopped. Every file is checked when it lands, and **Verify** compares the whole copy with your PC whenever you want and repairs anything that got damaged.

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
