// The start gate of the web client (ADR-035): the client runs only with storage that the browser
// does not delete by itself, so that it never downloads a store that can go away.

/// True if the browser gives persistent storage to this site. Asks the browser if it did not
/// give it before. One answer covers the store, the attachments, and the files of the client.
export async function persistent() {
  const storage = navigator.storage;
  if (!storage?.persist || !storage.persisted) return false;
  return (await storage.persisted()) || (await storage.persist());
}

/// How the user gets persistent storage in the browser with this user agent text: the name of
/// the browser and the steps. Most browsers give it to an installed web app and ask no question.
export function guide(agent, touchPoints = 0) {
  const ios = /iPhone|iPad|iPod/.test(agent) || (/Macintosh/.test(agent) && touchPoints > 1);
  if (ios) {
    return {
      browser: "Safari on iPhone and iPad",
      steps: ["Open this page in Safari.", "Tap the Share button, then Add to Home Screen.", "Open chaoz from the Home Screen."],
    };
  }
  const android = /Android/.test(agent);
  if (/Firefox\//.test(agent)) {
    return android
      ? { browser: "Firefox on Android", steps: ["Open the menu, then tap Add app to Home screen.", "Open chaoz from the Home screen."] }
      : {
          browser: "Firefox",
          steps: [
            "Select Try again. Firefox asks if this site can store data in persistent storage: select Allow.",
            "If Firefox does not ask, select the icon at the left of the address, and allow Store data in persistent storage there.",
          ],
        };
  }
  if (/Edg\//.test(agent)) {
    return { browser: "Microsoft Edge", steps: ["Open the menu, then Apps, then Install this site as an app.", "Open chaoz from the apps of your computer."] };
  }
  if (/Chrome\//.test(agent)) {
    return android
      ? { browser: "Chrome on Android", steps: ["Open the menu, then tap Add to Home screen, then Install.", "Open chaoz from the Home screen."] }
      : {
          browser: "Chrome",
          steps: ["Select the install icon at the right of the address. If there is none, open the menu, then Cast, save, and share, then Install page as app.", "Open chaoz from the apps of your computer."],
        };
  }
  if (/Safari\//.test(agent)) {
    return { browser: "Safari", steps: ["In the menu bar, select File, then Add to Dock.", "Open chaoz from the Dock."] };
  }
  return { browser: "this browser", steps: ["Install this page as an app, or add it to the home screen.", "Open chaoz from there."] };
}
