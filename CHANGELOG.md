# Changelog

All notable changes to Fit Steam Importer are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- A compact collections drawer in narrow windows. Short navigation transitions follow the system setting for reduced motion.
- A quieter desktop layout with System, Light and Dark appearance options in Settings. Each game now has separate Connections, Files & artwork and History tabs. Steam Deck, Activity and Settings move to the title bar when the sidebar is hidden.
- A library toolbar with game counts, grid and list views, built-in artwork for missing covers and a dedicated transfer panel on the game page.
- Experimental Linux and macOS builds with native windows, Steam discovery and system credential storage. The Windows installer and updater stay unchanged.

### Fixed

- Keyboard focus stays inside the control, even on clipped cover artwork. Returning to the library restores your place, and transfer updates preserve focus on Stop.
- Copy path now offers a selected path for manual copying when clipboard access fails.
- Send to Deck checks retained files on retry, accounts for temporary space and stops safely if verification fails. Recovery only completes removals recorded by this computer.

- Send to Deck keeps the copy error visible and offers a retry even while the Deck is offline. A copy interrupted just before its final checks can finish and get its playable tile.

## [1.2.0] - 2026-12-11

### Added

- The Steam Deck no longer falls asleep while a game is copied to it. The lock ends by itself about two minutes after the copy stops, even if Fit or the PC stopped.

### Changed

- **One tile per game on the Deck.** A game sent to the Deck no longer shows up twice. Once every file is there, its streaming tile plays the copy, and it goes back to streaming if the copy is stopped, breaks or is removed. **Settings → Steam Deck → Advanced → Copied games on the Deck** can keep a tile for each instead. A copy that isn't complete never has a tile.
- The Deck sync sends only covers that are new or changed, instead of every cover every time.
- **Remove from Deck** asks before it deletes a copy.
- If Fit or the PC stops while a copy is being updated, the game's tile streams until the update finishes instead of starting a half-updated game. A copy whose removal was interrupted is removed the next time Fit reaches the Deck.

### Fixed

- Steam on the Deck was never restarted after a change, because Fit's check for a running game always found itself. Removed shortcuts could come back as tiles that didn't start.

## [1.1.0] - 2026-12-10

### Added

- **Send to Deck**: copy a game from your games folder to the Deck so it plays there without the PC, with Proton turned on for it. Fit checks the free space first, sends only what changed, keeps the copy up to date when the game changes on the PC, and shows the progress live. A copy cut short by a dropped link, a sleeping Deck, Fit closing or the PC shutting down resumes where it stopped, and big files are only renamed into place once they are complete. Every file sent is checked by SHA-256 and sent again if it did not arrive intact, and **Verify** compares the whole copy with the PC and repairs damage. Tested against a real Deck with a chaos run (`scripts\deck-chaos.ps1`): dropped links, power cuts, Stop, Fit closing, a running game and silent damage.
- Links to [SSH Toggle for Decky](https://github.com/eduvhc/decky-ssh-toggle), the easiest way to switch the Deck's SSH on and off, from **Set up connection**, the troubleshooter and the Steam Deck guide, plus a tip on the Steam Deck settings page that stays closed once you close it.
- One search box for games and settings, grouped, with the keyboard.
- Sign in to the Deck with its password, kept only in Windows Credential Manager, or with Fit's own key. **Set up connection** guides you, finds the Deck, and asks before trusting a Deck whose key changed.
- **Troubleshoot**: checks Steam, collections, Vibepollo, the network and the Deck one by one, with a one-click fix where it is safe and a link to the right help section.
- **Report a problem**: a preview of exactly what would be shared, with IP addresses, Steam IDs, names, emails and passwords removed. Open it as a GitHub issue or save it as a zip; nothing is sent on its own.
- Live status for Steam, Vibepollo and the network, next to the Deck. The Deck icon, Settings and the troubleshooter follow along as things come and go.
- Fit checks for updates once a day, downloads them in the background with quiet progress, and **Restart to update** swaps the files in place with no installer window, reopening Fit where you were. Your settings, keys and history stay.
- Large libraries stay quick: with 5,000 games the first covers show in about a third of a second, and covers off screen are only drawn when you scroll to them.
- Keyboard and screen reader support checked against WCAG 2.1 AA on every screen. On a cover, Shift+F10 or the menu key opens its menu, including **Add to collection**, as an alternative to dragging.

### Changed

- Under the hood: typed commands and errors shared with the window, a versioned settings file that upgrades older ones, and a daily app log that **Report a problem** includes, redacted.
- Errors show one plain sentence; the technical detail stays in the log.
- The Deck status is now an icon in the title bar, like Activity and Settings.
- Every icon button has the same quiet hover.
- Higher contrast for counts, labels and red buttons; Fit honours Windows **Reduce motion** and works at 200% text size.
- The Setup checklist is now part of **Troubleshoot**, which opens on first start when something is missing.
- **Fix all** is the one way to repair everything at once. **Repair covers** in Settings and the Ctrl+K search take you there.
- If the settings or collections file is damaged, Fit keeps a copy before starting fresh, and the troubleshooter can repair or restore it.

### Fixed

- A Steam Deck step that had not counted anything yet showed "null" in its progress; it now shows 0.
- Closing Fit right after it starts could be ignored: the startup scan counted as a change in progress, so Fit asked to finish or cancel, and the next close request dismissed that question as **Keep open**. A scan no longer holds the close, the question is asked once, and a held close is logged with its reason.
- The Deck no longer shows an update waiting after a sync when nothing changed.
- Notifications no longer repeat; the same message is counted on one notice.
- Labels are never cut off with "…".
- Hover effects no longer overlap neighbours or spill out of their button.
- The cover grid fills the whole width, with no empty space on the right.
- A full Deck or a dropped connection during a sync leaves no half-written files, and the next sync finishes the job.

### Removed

- The separate Setup checklist window (use Troubleshoot).
- **Regenerate all covers** and the **Fix covers** command (use Fix all).
- The **Restart Steam** button in Settings. Fit still restarts Steam for you when **Restart Steam automatically** is on, and offers it after you change artwork.
- The demo video and GIF.

## [1.0.0] - 2026-12-08

First public release.

- Adds the games in your games folder to Steam, with covers and artwork.
- Sets them up for streaming in Vibepollo and puts them on your Steam Deck, showing every step of the sync.
- Fix all repairs covers, streaming and the Deck in one go.
- Collections by drag and drop, sent to Steam or the Deck if you like.
- Safe uninstall to the Recycle Bin, with undo.
- Live updates from your games folder, Steam and the Deck, with recent activity.

[Unreleased]: https://github.com/eduvhc/fit-steam-importer/compare/v1.2.0...HEAD
[1.2.0]: https://github.com/eduvhc/fit-steam-importer/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/eduvhc/fit-steam-importer/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/eduvhc/fit-steam-importer/releases/tag/v1.0.0
