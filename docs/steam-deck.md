# Steam Deck

Fit can put your PC games right into your Steam Deck's library. Each one shows up as a normal game tile. When you start it, the Deck streams it from your PC with Moonlight. You need [streaming](streaming.md) set up first.

![A Steam Deck sync, step by step](media/features/deck.png)

## Before you start

On the Deck:

1. Install **Moonlight** from the Discover store in Desktop Mode, and pair it with your PC.
2. Turn on SSH, so your PC can reach the Deck. SSH is a standard way for one computer to sign in to another. Set a password for the `deck` user with `passwd`, then run `sudo systemctl enable --now sshd`.

On the PC:

1. Add an SSH key for the Deck to your SSH agent. A password manager such as Bitwarden can hold the key for you. Fit never stores keys or passwords itself.

## Connect

1. Open **Settings → Steam Deck**.
2. Check the **Deck address**. The default is `steamdeck.local`, which works on most home networks.
3. Click **Test connection**. You see each step as it runs. If one fails, it tells you why in plain words, for example *Deck asleep or offline*.

When the Deck is connected, the Deck logo in the title bar has a green dot.

## Sync

Click **Sync now** on the Steam Deck card, or **Update the Deck now** in Ctrl+K. Fit shows each step: connecting, reading, planning, uploading artwork, writing and checking. Steam on the Deck restarts at the end, so the new games appear. If a game is running on the Deck, Fit waits.

With **Sync the Deck automatically** on (the default), Fit updates the Deck by itself when it comes online and something has changed.

## Keep a game off the Deck

Open the game page, click **Remove…** and choose **Don't sync to Deck**. It disappears from the Deck on the next sync. **Settings → Steam Deck → Advanced → Excluded apps** lists everything you kept off, with **Restore**.

Programs that are not games, such as OBS Studio, are never sent to the Deck.

## Collections on the Deck

Fit adds two collections on the Deck, **PC · Steam** and **PC · Non-Steam**. Your own [collections](collections.md) can go to the Deck too: right-click one in the sidebar and tick **Sync to Steam Deck**. Collections you made on the Deck yourself are never changed.

## Something went wrong

- **Deck asleep or offline:** wake the Deck and make sure it is on the same network.
- **SSH key unavailable:** unlock your password manager and try again.
- **Collections do not appear:** open Steam once in Desktop Mode, then sync again.

More in [Troubleshooting](troubleshooting.md).
