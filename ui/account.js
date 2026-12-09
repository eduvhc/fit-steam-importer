// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { toast } from "./activity.js";
import { invoke } from "./common.js";

export const signInRequired = "Sign in to Vibepollo to change its apps.";
const listeners = new Set();

export const onAccountChange = (listener) => listeners.add(listener);

export async function account() {
  return invoke("vibepollo_account").catch(() => null);
}

async function announce() {
  const user = await account();
  for (const listener of listeners) listener(user);
}

export async function signIn() {
  const dialog = document.getElementById("sign-in-dialog");
  const user = document.getElementById("sign-in-user");
  const password = document.getElementById("sign-in-password");
  const error = document.getElementById("sign-in-error");
  error.textContent = "";
  password.value = "";
  for (;;) {
    dialog.returnValue = "";
    const closed = new Promise((resolve) => dialog.addEventListener("close", resolve, { once: true }));
    dialog.showModal();
    (user.value ? password : user).focus();
    await closed;
    if (dialog.returnValue !== "sign-in") return false;
    try {
      await invoke("vibepollo_sign_in", { username: user.value, password: password.value });
      password.value = "";
      await announce();
      toast("Signed in to Vibepollo.");
      return true;
    } catch (failure) {
      error.textContent = String(failure);
    }
  }
}

export async function signOut() {
  await invoke("vibepollo_sign_out");
  await announce();
  toast("Signed out of Vibepollo.");
}

export async function withVibepollo(call) {
  try {
    return await call();
  } catch (error) {
    if (String(error) !== signInRequired || !(await signIn())) throw error;
    return call();
  }
}
