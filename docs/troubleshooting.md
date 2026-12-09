# Troubleshooting

Most problems show up in two places: a **Needs attention** banner at the top of the library, and the **clock** button in the title bar, which opens recent activity. A red dot on the clock means something failed.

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

See [Steam Deck](steam-deck.md#something-went-wrong). Click **View sync steps** in recent activity to see the last run, with the reason it stopped.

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
