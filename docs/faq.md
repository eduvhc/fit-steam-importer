# FAQ

## Does Fit download or install games?

No. It only works with games already on your PC. It downloads artwork from Steam and, if you add a key, SteamGridDB.

## Will it break my Steam shortcuts?

No. Fit keeps existing shortcuts with their artwork, saves a copy of Steam's shortcut file before each change, and only restarts Steam when no game is running.

## Do I need Vibepollo or a Steam Deck?

No. Both are optional. Without them, Fit simply adds your games to Steam with good covers.

## Which folders count as games?

Every folder directly inside your games folder is one game, except:

- folders whose names start with `_` or `.`, such as `_covers`;
- software projects, such as a folder with a `.git` or `package.json` inside;
- folders that contain an empty file named `fit-import-ignore`.

Your installed Steam games are shown too.

## How do I get better covers?

Add a free SteamGridDB key:

1. Go to steamgriddb.com and sign in with Steam.
2. Open your profile menu → **Preferences** → **API**, and click **Generate API Key**.
3. In Fit, open **Settings → Library**, paste the key and click **Save key**.

The key is kept in Windows Credential Manager, never in a file.

## Can I use the keyboard for everything?

Yes. Press **Ctrl+K** to find any game, action or setting. Press **/** to search, the arrow keys to move between covers, **Enter** to open and **Esc** to go back. Shift+F10 opens a cover's menu.

![The command palette](media/features/palette.png)

## Where are my settings kept?

In `%LOCALAPPDATA%\local.fit.steamimporter`. Passwords and keys are in Windows Credential Manager.

## Is there a command line?

Yes, for checks that change nothing. See [For developers](developers.md#command-line).

## Is Fit made by Valve?

No. Steam and Steam Deck are trademarks of Valve Corporation. Fit is not affiliated with or endorsed by Valve.
