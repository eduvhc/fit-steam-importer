// Plain logic for the Steam Deck "Set up connection" sheet.
/** @typedef {{ auth?: import("./bindings").DeckAuth, hasPassword?: boolean, hasKey?: boolean } | null | undefined} SignIn */

/** @type {Record<string, string>} */
export const SIGN_IN_LABELS = { agent: "a key from your SSH agent", password: "the Deck password", key: "Fit's own key" };

/** @param {SignIn} info */
export function signInText(info) {
  const how = SIGN_IN_LABELS[info?.auth ?? ""] || SIGN_IN_LABELS.agent;
  return "Fit signs in with " + how + ".";
}

/** @param {unknown} message */
export const hostKeyChanged = (message) => /host key changed/i.test(String(message || ""));

/** What the sheet offers next, given the sign-in state and the last test result. */
/** @param {SignIn} info @param {{ ok: boolean, message?: string } | null | undefined} result */
export function offers(info, result) {
  const failed = result && !result.ok;
  return {
    trustNewKey: !!failed && hostKeyChanged(result?.message),
    useKey: info?.auth !== "key" && !!info?.hasPassword,
    forgetPassword: !!info?.hasPassword,
    useAgent: info?.auth !== "agent",
  };
}

/** SSH Toggle for Decky: SSH on and off from the Quick Access Menu, never at boot. */
export const SSH_TOGGLE = "https://github.com/eduvhc/decky-ssh-toggle";

/**
 * The SSH Toggle tip on the Deck page: never without a Deck, never once closed, and worded for the
 * moment the Deck does not answer, when SSH being off is the likely reason.
 * @param {{ deckEnabled?: boolean, deckHost?: string, sshTipDismissed?: boolean } | null | undefined} settings
 * @param {boolean | null | undefined} online
 */
export function sshTip(settings, online) {
  if (!settings?.deckEnabled || !settings.deckHost?.trim() || settings.sshTipDismissed) return null;
  return online === false
    ? { urgent: true, text: "The Deck isn't answering. If SSH is off, switch it on from the Quick Access Menu with SSH Toggle for Decky." }
    : { urgent: false, text: "Tip: Turn SSH on and off from your Deck's Quick Access Menu with SSH Toggle for Decky." };
}

export const SETUP_STEPS = [
  { title: "Set a password on the Deck", text: "Switch the Deck to Desktop Mode, open Konsole and type:", code: "passwd" },
  { title: "Turn on SSH", text: "In the same Konsole window, type:", code: "sudo systemctl enable --now sshd", link: { label: "Get SSH Toggle for Decky", url: SSH_TOGGLE } },
];
