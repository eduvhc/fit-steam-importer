# Steam Deck

Fit can put your PC games right into your Steam Deck's library. Each one shows up as a normal game tile. When you start it, the Deck streams it from your PC with Moonlight. You need [streaming](streaming.md) set up first.

![A Steam Deck sync, step by step](media/features/deck.png)

## Before you start

On the Deck, install **Moonlight** from the Discover store in Desktop Mode, and pair it with your PC.

## Easiest way to turn on SSH

[SSH Toggle](https://github.com/eduvhc/decky-ssh-toggle) is a small [Decky Loader](https://decky.xyz) plugin that switches SSH on and off from the Quick Access Menu. It never turns SSH on at boot, so it stays off unless you want it.

1. Install [Decky Loader](https://decky.xyz) on the Deck.
2. Install SSH Toggle from its [releases](https://github.com/eduvhc/decky-ssh-toggle/releases).
3. Press the **...** button, open SSH Toggle and switch **SSH** on.
4. Sync in Fit.
5. Switch **SSH** off again when you're done.

You still need a password on the Deck (step 1 below). If you'd rather not use a plugin, turn SSH on by hand as in step 2 below.

## Connect

Fit signs in to the Deck with SSH, a standard way for one computer to sign in to another. Open **Settings → Steam Deck** and click **Set up** next to **Set up connection**. The sheet walks you through it:

1. **Set a password on the Deck.** Switch the Deck to Desktop Mode, open **Konsole** and type `passwd`. Choose a password; you will type it in Fit in a moment.
2. **Turn on SSH.** In the same Konsole window, type `sudo systemctl enable --now sshd` and enter the password again. Or use [SSH Toggle](#easiest-way-to-turn-on-ssh) instead. The sheet links to it.
3. **Find my Deck.** Fit looks for `steamdeck.local`, the name most home networks give the Deck. You can also type its address in **Deck address**.
4. **Deck password.** Type the password and click **Save**. Fit keeps it only in Windows Credential Manager. It never shows it, logs it or writes it to a file.
5. **Test connection.** You get one plain answer: connected, or what to fix.
6. **Use a key instead (recommended).** Fit makes a key of its own, uses the password once to add it to the Deck, checks that it works and signs in with the key from then on. You can forget the password afterwards.

Already use an SSH agent, such as Bitwarden, with a key for the Deck? Choose **Use my SSH agent instead**.

The first time Fit connects, it remembers the Deck's identity (its host key). If that changes, for example after you reset the Deck, Fit stops and says so. If you know why it changed, click **Trust the new key**.

When the Deck is connected, the Steam Deck indicator has a green dot.
## Sync

Click **Sync now** on the Steam Deck card, or **Update the Deck now** in Ctrl+K. Fit shows each step: connecting, reading, planning, uploading artwork, writing and checking. Steam on the Deck restarts at the end, so the new games appear. If a game is running on the Deck, Fit waits.

With **Sync the Deck automatically** on (the default), Fit updates the Deck by itself when it comes online and something has changed.

## Send a game to the Deck

Streaming needs the PC on. To play a game on the Deck by itself, open its page and choose **Send to Deck** under **Connections**. Choose a Windows game with an `.exe` inside its folder. The Deck uses Proton to run it. Install Steam games on the Deck through Steam.

- Fit checks the Deck's free space first and keeps 1 GB spare. If there is not enough room, it says how much more it needs and writes nothing.
- The game goes to **Games/Fit** in the Deck's home folder, with Proton turned on.
- **One tile per game** (the default): once every file is on the Deck, the game's streaming tile plays the copy instead. Until then, or if the copy is stopped, breaks or is removed, the same tile streams from the PC. A game that does not stream gets a tile of its own in the **On the Deck** collection. Prefer both? **Settings → Steam Deck → Advanced → Copied games on the Deck → A tile for each** keeps the streaming tile and adds one for the copy, with the same artwork. Either way, a copy that isn't complete never has a tile.
- The page shows the progress, speed and time left. **Stop** keeps what was sent.
- Fit checks the copy every 30 seconds while the Deck is online. When the game changes on the PC it shows **Changed on the PC** with **Update now**, and with **Sync the Deck automatically** on it updates the copy by itself. Only the files that changed are sent.
- If the WiFi drops, the Deck sleeps, you close Fit or the PC shuts down, nothing already sent is lost. Big files are written as a part file and only renamed when complete, so a game never starts with half a file, and the next send continues where it stopped.
- Every file is checked when it lands: Fit compares a SHA-256 checksum on the PC and on the Deck, and sends anything that didn't arrive intact again.
- **Verify** (shown when the copy is up to date) reads the whole copy on the Deck and compares it with the PC. Damaged files are removed and sent again, and the page tells you how many there were. Use it if a game on the Deck crashes or behaves oddly.
- Fit never updates a copy while that game is running on the Deck. The page says so and the copy is updated once the game closes.
- While a copy is under way, a second **Send to Deck** and a Deck sync wait their turn; Fit does one Deck job at a time.
- **The Deck stays awake while it copies.** Fit holds a sleep lock on the Deck that ends by itself about two minutes after the copy stops, even if Fit or the PC stopped. You can still put the Deck to sleep with the power button; the copy continues when it wakes.
- **If Fit or the PC stops midway**, nothing is lost or left broken. A copy carries on from where it stopped (automatically when automatic Deck updates are on). While a copy that already played is being updated, its tile streams instead, so it never starts a half-updated game. A removal that stopped before deleting the files is finished the next time Fit reaches the Deck. Fit only finishes removals recorded on this computer. Each game folder is a mirror of its source, so keep extra files elsewhere and use one computer to manage each folder. After an interruption Fit checks files already on the Deck before finishing the copy.
- **Remove from Deck** asks first, then deletes the copy and frees the space. The game's tile streams again, or goes if the game does not stream.

## Keep a game off the Deck

Open the game page, click **Remove…** and choose **Don't sync to Deck**. It disappears from the Deck on the next sync. **Settings → Steam Deck → Advanced → Excluded apps** lists everything you kept off, with **Restore**.

Programs that are not games, such as OBS Studio, are never sent to the Deck.

## Collections on the Deck

Fit adds two collections on the Deck, **PC · Steam** and **PC · Non-Steam**. Your own [collections](collections.md) can go to the Deck too: right-click one in the sidebar and tick **Sync to Steam Deck**. Collections you made on the Deck yourself are never changed.

## Something went wrong

- **Deck not found:** check the address, or click **Find my Deck** in **Set up connection**.
- **SSH is off on the Deck:** switch it on in [SSH Toggle](#easiest-way-to-turn-on-ssh), or in Konsole run `sudo systemctl enable --now sshd`.
- **Wrong Deck password:** type it again in **Set up connection** and click **Save**.
- **The Deck's SSH host key changed:** if you reset or reinstalled the Deck, click **Trust the new key**.
- **Deck asleep or offline:** wake the Deck and make sure it is on the same network.
- **SSH key unavailable:** you sign in with an SSH agent; unlock it (for example Bitwarden) and try again.
- **Collections do not appear:** open Steam once in Desktop Mode, then sync again.
- **Connection to the Deck dropped** (Send to Deck): what was copied is kept. Send again when the Deck is back, or leave it to Fit, which continues when the Deck comes online.
- **Not fully copied yet:** a send stopped part way. **Update now** sends the rest. If the Deck went offline, wake it and click **Try again** on the game page. A copy that needs checking is verified before it becomes playable.
- **Not enough space on the Deck:** free space on the Deck or remove another copy. Fit says how much more it needs and keeps 1 GB spare.
- **A copied game crashes on the Deck:** click **Verify** on its page.

More in [Troubleshooting](troubleshooting.md).
