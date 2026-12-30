// A launcher and the process performing its network requests can have different
// UIDs. These are suggestions, not implicit additions to the user's VPN scope.
export const GOOGLE_APP = "com.google.android.googlequicksearchbox";
export const GOOGLE_PLAY = "com.google.android.gms";
const clients = [
  "com.google.android.apps.bard", GOOGLE_APP, "com.android.chrome",
  "com.chrome.beta", "com.chrome.dev", "com.chrome.canary", "com.google.android.youtube",
];

export function googleLinks(names: ReadonlySet<string>) {
  return {
    host: names.has("com.google.android.apps.bard") && !names.has(GOOGLE_APP),
    play: !names.has(GOOGLE_PLAY) && clients.some(name => names.has(name)),
  };
}
