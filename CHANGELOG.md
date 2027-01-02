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

## server 0.3.27, core 0.3.19 — 2 January 2027 — nyx24 syncs character profiles and season rules

### Added
- The nyx24 app can now show your character sheet from chaoz: the token of the nyx24 endpoint may read your profile notes. It sees no other notes.
- The nyx24 app can now keep one profile note for each of your characters up to date, with no screenshots: it writes the character, the items and the skills that it read on your computer. A build goal that you wrote in Game Builds stays. A profile also names its game, and an affix can carry the stat key of the calculation of nyx24.
- The nyx24 app can now keep the rules of each game season, its Book of the Night with the damage formulas and constants, in chaoz. Claude or ChatGPT can read these rules, research a new season on the web, and save it, and nyx24 then uses the newer season. A season block with a missing or wrong value is refused with the name of the field.

## app 0.1.25, server 0.3.26, core 0.3.18 — 1 January 2027 — nyx24 deletes read screenshots, and the inbox images stay on the server

### Added
- nyx24 can now delete the screenshots that an agent has read, right after each poll, so they leave the server within seconds. Its token can delete only screenshots that are marked as read. It cannot delete one by name, and it still cannot read your profile.

### Changed
- The sync no longer downloads the screenshots in the inbox of nyx24 to your devices, because they are large and temporary. To see them, click Sync Images in the inbox in Game Builds, or choose Note › Sync Images on the Mac.

## app 0.1.24, server 0.3.25, core 0.3.17 — 1 January 2027 — Game Builds for nyx24

### Added
- A new view, Game Builds, shows the game data notes of nyx24. These are notes with the tag #nyx24 or a tag below it, such as #nyx24/d4. They stay out of All Notes, Todo, Today, the tag list, and search. A search in Game Builds finds them, and agents get them over MCP.
- nyx24 can upload the screenshots of a game session to its inbox note (a note with #nyx24/inbox), up to 20 in one call. A frame that the inbox has already is not stored again.
- When an agent has read a screenshot of nyx24, it can delete it for good. The screenshot does not go to the trash, and its image leaves the server. A screenshot that nobody reads goes after 14 days.
- Agents can keep a character of nyx24 in a profile note: the items, the skills, the paragon boards, and the build goal. chaoz refuses a value that does not fit and names it, and a new item in a slot keeps the old one under History.
- A profile of nyx24 opens in Game Builds. It shows the character, the build goal, the equipped slots, the skills, the paragon boards, and the inbox of screenshots. You can compare an item with the one before it, enter an item or a build goal by hand, and delete the screenshots that an agent has read.
- In Settings › AI Endpoints, one button makes the endpoint for nyx24. Its token can only upload screenshots and read the inbox. Claude and ChatGPT sign in to the same address and get all tools for your game notes.

### Changed
- One request to the server can now have 34 MB, not 32 MB, so that one upload of nyx24 fits.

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
