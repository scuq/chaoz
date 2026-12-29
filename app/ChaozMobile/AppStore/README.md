# AppStore - the material to enter in App Store Connect

## BLUF

This directory holds the text of the App Store listing of the chaoz iOS app (F116), one file for each field, so a copy takes exactly one field.
The answers for the forms are below.
The state of this file is 2026-12-29, for version 0.1.22 of the app.
Never write real credentials in this directory: the reviewer account stays in App Store Connect only.
Nothing here is legal advice.

## Text fields

| Field in App Store Connect | File | Limit | Count |
|---|---|---|---|
| Name | `name.txt` | 30 | 5 |
| Subtitle | `subtitle.txt` | 30 | 26 |
| Promotional Text | `promotional-text.txt` | 170 | 158 |
| Description | `description.txt` | 4000 | 1272 |
| Keywords | `keywords.txt` | 100 bytes | 92 |
| What's New in This Version | `whats-new.txt` | 4000 | 326 |
| App Review Information, Notes | `review-notes.txt` | 4000 | 2063 |

- The name must be unique on the App Store. If chaoz is taken, use `chaoz notes`.
- `keywords.txt` has commas and no spaces after the commas. It does not repeat the name, because Apple indexes the name already.
- `whats-new.txt` is for the first version. Write a new text for each version.
- `review-notes.txt` has four placeholders: `<server>`, `<reviewer user>`, `<password>`, and `<totp secret>`. Replace them in App Store Connect.

## App information

| Field | Answer |
|---|---|
| Bundle ID | `at.73c.chaoz` |
| SKU | `chaoz-ios` |
| Primary language | English (U.S.) |
| Primary category | Productivity |
| Secondary category | Utilities (the owner decides) |
| Price | Free |
| Privacy policy URL | <https://github.com/scuq/chaoz/blob/main/docs/privacy.md> |
| Support URL | <https://github.com/scuq/chaoz/blob/main/docs/support.md> |
| Marketing URL | none |
| Copyright | `2026 <owner name>` (the owner fills in the name) |

The policy and the support page are in [../../../docs/privacy.md](../../../docs/privacy.md) and [../../../docs/support.md](../../../docs/support.md).
Apple opens the URLs, so they work only while the repository is public.

## App privacy

Answer: Data Not Collected. Tracking: no.
This agrees with `App/PrivacyInfo.xcprivacy`, which has no collected data types and no tracking.

The reason: Apple counts data as collected when it leaves the device and the developer or a partner keeps it.
The app sends notes only to the server whose address the user types, and it has no server of its own, no analytics, and no crash reports.

Open point for the owner: if the server of the owner gives accounts to other people, the owner holds their notes as the operator.
Then declare, linked to the user, for App Functionality, not for tracking: User Content (Other User Content), Identifiers (User ID), and Identifiers (Device ID) for the device list and the connection log.
Change `PrivacyInfo.xcprivacy` in the same way, because the label and the manifest must say the same.

Required-reason APIs in the manifests of the app, the share extension, and the widget:

- `NSPrivacyAccessedAPICategoryUserDefaults`, reason `CA92.1`: settings of the app.
- `NSPrivacyAccessedAPICategoryFileTimestamp`, reason `C617.1`: files in the container of the app.
- `NSPrivacyAccessedAPICategorySystemBootTime`, reason `35F9.1`: time measurement.

## Age rating

Answer what the questionnaire asks, because the wording can change:

- Violence, sexual content, nudity, profanity, horror, drugs, alcohol, gambling, and contests: none.
- User-generated content: no. The app shows only the notes of the user and notes that another user shared with that user on their server. It has no public content, no chat, and no profiles.
- Unrestricted web access: no. The only browser is the sign-in sheet of the server that the user typed.
- Advertising: none. Made for Kids: no.

Read the rating that App Store Connect computes. The expected rating is 4+.

## Export compliance

The project sets `ITSAppUsesNonExemptEncryption` to `NO` (`scripts/ios-project.py`), so App Store Connect asks no encryption questions for a build.

What the app binary contains:

- TLS for HTTPS to the server, from rustls with ring in the Rust core (`sync/`). This is a standard protocol, but the library is in the app and not in the system.
- SHA-256 for the PKCE challenge of the sign-in and for the hashes of attachments.
- Security.framework for the keychain.
- No encryption of notes. The encryption crates of the server (`chacha20poly1305`, `argon2`) are not in the app.

UNVERIFIED: Apple exempts encryption that is limited to HTTPS and authentication, but the TLS library is not the one of iOS.
The chalk app answered "standard encryption algorithms instead of, or in addition to, the encryption within Apple's operating system" for a bundled TLS library.
The owner checks the current text of Apple before the first App Store submission.
If the exemption does not apply, remove the key from the project, and answer the questions for each build: encryption yes, standard algorithms, no proprietary algorithms.
Then France needs an encryption declaration, or France is excluded from the availability.

## Screenshots

The app targets iPhone and iPad (`TARGETED_DEVICE_FAMILY` is 1,2), so App Store Connect needs one set for each.

| Slot | Size in pixels | Directory |
|---|---|---|
| iPhone, 6.9-inch display | 1320 by 2868 | `screenshots/iphone-6.9/` |
| iPad, 13-inch display | 2064 by 2752 | `screenshots/ipad-13/` |

The screenshots are not made yet.
Make them in the iOS 27 Simulator with dark appearance, the status bar at 9:41, and demo notes only.
Five screens: the list with the search, a text note, an outline, the widget and the control, and a reminder.

## Review

Before you submit:

- Make the reviewer account on the server with an invite link (`invite new`, see [../../../docs/server.md](../../../docs/server.md)), finish the TOTP setup, and keep the TOTP secret for the notes.
- Put two or three demo notes in the account, so that the reviewer sees a sync.
- Fill in Contact name, phone number, and email address in App Review Information. The notes do not repeat them.
- Choose the processed build, and the release type: manual, automatic, or phased.

Open point for the owner, guideline 5.1.1(v): an app that makes accounts must let the user delete the account in the app.
The app makes no account, but the sign-in page of a server with open registration can link to the sign-up page.
If the review counts that as account creation in the app, the app needs a way to delete the account, or the review server needs registration `invite` or `closed`.
