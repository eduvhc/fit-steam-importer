# Troubleshooting

Most problems show up in two places: a **Needs attention** banner at the top of the library, and the **clock** button in the title bar, which opens recent activity. A red dot on the clock means something failed.

## Run the troubleshooter

Open **Settings → About & logs → Troubleshoot**, type *troubleshoot* in the search box, or click **Troubleshoot** on any error message. Fit checks, one at a time:

- the settings file;
- Steam on this PC, and whether its shortcuts file can be read and written;
- your collections;
- Vibepollo, and whether it accepts the saved sign-in;
- the network and the Steam store, where covers come from;
- the Deck, if it is turned on: found on the network, SSH port open, sign-in, free space, and Steam;
- updates.

Each line turns ✓, ! or ✕. A problem comes with one button that fixes it where that is safe (**Retry**, **Check again**, **Set up connection**, **Sign in**, **Repair**, **Restore**) and a **Help** link to the matching section below. The summary at the top says *Everything looks good*, or where to start.

## Report a problem

Click **Report problem** on an error message or in the troubleshooter, or open **Settings → About & logs → Report a problem**. Fit shows exactly what would be shared: the version, Windows, the error, the troubleshooter results, the last Deck run, recent log lines and Fit's checks. IP addresses, Steam IDs, user and computer names, folders under your user profile, emails, passwords, tokens and keys are removed first.

- **Open on GitHub** opens a prefilled issue in your browser. Read it, then submit it yourself.
- **Save report** saves the same details as a zip in Downloads, to attach to the issue.

Fit never uploads anything on its own.

## Settings were reset

If the settings file is damaged, Fit starts with its defaults and keeps the damaged file as `settings.json.broken` in the app data folder. In the troubleshooter, **Repair** writes a clean settings file; **Restore** puts the old one back.

## Steam was not found

Install Steam, start it and sign in once, then click **Check again**.

## Steam files are locked or damaged

Fit never writes Steam's shortcuts file while Steam is running, and never rewrites a file it cannot read. If the file is read-only, clear **Read-only** in its Properties. If it is damaged, restart Steam so it rebuilds it.

## Collections are missing

If the collections file is damaged, Fit keeps it as `collections.json.broken` in the app data folder and starts from an empty list.

## Covers do not download

Covers come from the Steam store and SteamGridDB. With no internet, or when the store asks Fit to slow down, games still work and covers arrive on the next scan. Click **Retry** in the troubleshooter once the connection is back.

## The Deck is full

Free some space on the Deck, then sync again. A sync never leaves a half-written file: each file on the Deck is only replaced once it is complete, and a retried sync picks up where it stopped.

## Fix all

![Fix all working through its list](media/features/fix-all.png)

Click **Fix all** in the Needs attention banner, or press Ctrl+K and type *fix all*. Fit lists what it will do, then does it one step at a time:

- repairs broken covers;
- finds artwork for games that have none;
- adds games that are in Steam but don't stream yet;
- updates the Deck once at the end.

You can **Skip** any step, or **Stop after this step**. A notification sums up what was fixed.

## A game has no cover

Hover the cover and click **Find artwork**, or open the game page and click **Change artwork**. Pick a picture from Steam or SteamGridDB, or upload your own. Steam shows new artwork after it restarts.

## Fit can't tell which program starts a game

Open the game page and click **Choose executable**. Pick the `.exe` that starts the game, not an installer or a crash reporter.

## Steam does not show new games

Steam only reads its game list when it starts. Turn on **Restart Steam automatically** in Settings → Overview, and Fit restarts Steam for you when no game is running. Otherwise, close Steam and open it again.

## Streaming does not work

- Make sure Vibepollo is running on the PC.
- Check **Settings → Overview**. If the Streaming card says *Needs attention*, click **Sign in**.
- If an old cover shows in Moonlight, see [Streaming](streaming.md#covers-look-old-in-moonlight).

## The Deck does not sync

See [Steam Deck](steam-deck.md#something-went-wrong). Click **View sync steps** in recent activity to see the last run, with the reason it stopped. If **Send to Deck** stops or is waiting for the Deck, the game page shows the reason and a **Try again** button. Wake the Deck and check its connection before retrying.

## Undo a mistake

Removing a game from Steam or streaming, changing a collection and changing a setting all happen at once. A notification offers **Undo** for 8 seconds. Undo puts things back exactly.

Uninstalling a game is the one thing Fit always asks about first.

![The uninstall preview](media/features/uninstall.png)

## Uninstall safely

Open a game, click **Remove…** and choose **Uninstall…**. Fit shows everything it will remove and how big it is. The game folder goes to the Recycle Bin. Leftovers such as saved games are listed but never ticked unless you tick them. Fit refuses to delete anything outside your games folder, or while the game or Steam is busy.

## Refreshing

Press **F5**, **Ctrl+R** or **Scan now** to check for changes. The library updates in place: your scroll position, search and selection stay. Fit also watches your games folder and Steam, so you rarely need to refresh at all.

## Still stuck

Open **Settings → About & logs** and click **Technical log**. It records what Fit did in detail. If you report a problem, include the last lines, after removing anything personal.
