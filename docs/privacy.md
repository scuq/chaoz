# Privacy policy of the chaoz apps

This policy is for the chaoz app for iPhone and iPad, the chaoz app for Mac, and the command-line tool.
The state of this file is 2026-12-29.

## BLUF

The apps collect no data.
Your notes stay on your device.
If you sign in to a chaoz server, the app sends your notes to that server and to no other place.

## What stays on the device

The app keeps your notes, outlines, pictures, and files in a store on your device.
On iPhone and iPad, the store is in a container that only the app, its share extension, and its widget can read.
The sign-in tokens of a server are in the keychain of the device.

## What goes to a server

Sync is optional, and it is off until you sign in.
When you sign in, the app sends your notes and their versions to the server whose address you typed, over HTTPS.
The operator of that server can read the notes on the server (see "Local-first data with a server that reads the notes" in [principles.md](principles.md)).
The server keeps the account name, the devices that signed in, and a connection log of 30 days ([server.md](server.md)).
The privacy policy of that operator applies to the data on the server.
If you run your own server, you are that operator.

## What the apps do not do

- No advertising, no analytics, no crash reports, and no tracking.
- No data goes to the developer or to a third party.
- Reminders are local notifications. No push service is used.

## Remove your data

Delete the app to remove the notes on the device.
In the app, Sync, then Sign Out and Remove the Notes, removes the notes on the device and keeps the account.
To delete an account and its notes on a server, ask the operator of the server.

## Children

chaoz is not made for children.

## Contact

Open an issue at <https://github.com/scuq/chaoz/issues>.
