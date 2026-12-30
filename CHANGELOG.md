# Changelog

What changed in chaoz, in plain language, newest first.
chaoz has three parts, and each part has its own version:

- app: the app for macOS, iPhone, and iPad
- core: the core of the clients and the command-line tool
- server: the server and the web client

A release heading names the version of each part that it releases.
The build on main makes the git tags `app-vX.Y.Z`, `server-vX.Y.Z`, and `core-vX.Y.Z`.
The history before 30 December 2026 is in the git log only.

---

## app 0.1.23, server 0.3.24, core 0.3.16 — 30 December 2026 — The iOS app, card ratings on the Mac, and true change times after a sync

### Added
- chaoz has an app for iPhone and iPad, installed through TestFlight. It has the sidebar, the note list, search, and the editor for text notes and outlines. On an iPad with a keyboard, the keys of the Mac app work.
- The iOS app signs in to your server and syncs. It syncs at launch, when you go back to the app, while the app is open, and at times in the background.
- On iPhone and iPad, you can make a note in one or two taps. Use the share sheet of another app, a widget, a Control Center control, or the Action button.
- On iPhone and iPad, a task with a date and a time gives a notification with the chaoz chime. A tap on the notification opens the note at the task.
- On iPhone and iPad, you can archive a note. Swipe the note in the list, or open the menu of the note. In the Archive list, the same action moves the note out of the archive. On an iPad keyboard, press Control-Command-A.
- The Mac app now shows the star ratings on cards, as the web client does. Click a star to rate a card from one to five, for example a movie in Watch Tracker. Click the current rating again to remove it.

### Fixed
- A note with a wide table no longer scrolls sideways on a narrow screen, such as a phone. The table scrolls in its own box, and the rest of the note fits the screen.
- After a sync, a note keeps the time of its last change. Before, a device gave each note that it received the time of the sync, so on a new device Today listed all notes. Text that changed before this release has no stored time. Such a note shows the time of its creation or of its last move.
