// Reminders of tasks (F106, ADR-047): a task "- [ ] call Anna @2026-12-22 14:30" reminds the user
// at that local time. The core gives the reminders of the open tasks as [note, item, at, text].
// While a tab is open, the page shows a browser notification for each reminder that is due. A
// reminder that came while no tab was open shows once, at the next start.

const KEY = "chaoz.reminders.checked";
/// At most this many reminders that were missed show at a start.
export const MISSED_MAX = 5;

/// The local time of "YYYY-MM-DD HH:MM", in milliseconds, or NaN.
export function timeOf(at) {
  const m = /^(\d{4})-(\d{2})-(\d{2}) (\d{2}):(\d{2})$/.exec(at);
  return m ? new Date(+m[1], +m[2] - 1, +m[3], +m[4], +m[5]).getTime() : NaN;
}

/// The reminders that are due after `since` and at or before `now`, the earliest first; of the
/// missed ones (due before `start`), only the last MISSED_MAX.
export function due(rows, since, now, start = since) {
  const all = rows.filter((r) => {
    const t = timeOf(r[2]);
    return t > since && t <= now;
  });
  const missed = all.filter((r) => timeOf(r[2]) < start);
  return [...missed.slice(-MISSED_MAX), ...all.filter((r) => timeOf(r[2]) >= start)];
}

/// True if the browser can show notifications and the user allowed them.
export const allowed = () => typeof Notification !== "undefined" && Notification.permission === "granted";

/// Asks the user to allow notifications; gives the answer: granted, denied, or default.
export async function allow() {
  if (typeof Notification === "undefined") return "denied";
  return Notification.requestPermission();
}

/// Checks the reminders each 30 seconds: `rows()` gives them, `open(note)` opens a note.
/// Gives a function that stops the checks.
export function watchReminders(rows, open, every = 30_000) {
  const start = Date.now();
  // The first start of the page: no reminder of the past.
  let since = Number(localStorage.getItem(KEY) ?? start);
  async function check() {
    const now = Date.now();
    if (!allowed()) {
      since = now;
      localStorage.setItem(KEY, String(now));
      return;
    }
    for (const [note, , at, text] of due(await rows(), since, now, start)) {
      const n = new Notification(text || "Reminder", { body: `chaoz · ${at}`, tag: `${note}|${at}|${text}` });
      n.onclick = () => {
        window.focus();
        open(note);
        n.close();
      };
    }
    since = now;
    localStorage.setItem(KEY, String(now));
  }
  check();
  const timer = setInterval(check, every);
  return () => clearInterval(timer);
}
