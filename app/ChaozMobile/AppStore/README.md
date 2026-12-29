# AppStore - the material to enter in App Store Connect

## BLUF

This directory holds the text of the App Store listing of the chaoz iOS app (F116), one file for each field, so a copy takes exactly one field.
The answers for the forms are below.
The state of this file is 2026-12-29, for version 0.1.22 of the app.
Never write credentials in this directory.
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
| App Review Information, Notes | `review-notes.txt` | 4000 | 1783 |

- The name must be unique on the App Store. If chaoz is taken, use `chaoz notes`.
- `keywords.txt` has commas and no spaces after the commas. It does not repeat the name, because Apple indexes the name already.
- `whats-new.txt` is for the first version. Write a new text for each version.
- `review-notes.txt` has no placeholders. The review gets no server account: the owner decided on 2026-12-29 that the review tests the app without sync.

## App information

| Field | Answer |
|---|---|
| Bundle ID | `at.73c.chaoz` |
| SKU | `chaoz-ios` |
| Primary language | English (U.S.) |
| Primary category | Productivity |
| Secondary category | Utilities (the owner decides) |
| Price | Free |
| Availability | All countries except France (decision of the owner, 2026-12-29; see Export compliance) |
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

The owner decided on 2026-12-29: Data Not Collected. A person who runs a server, or who uses the server of another person, decides about the data on that server.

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

The project has no key `ITSAppUsesNonExemptEncryption` (`scripts/ios-project.py`), so App Store Connect asks the encryption questions for each build, also for TestFlight.
A build shows "Missing Compliance" until you answer.

What the app binary contains:

- TLS for HTTPS to the server, from rustls with ring in the Rust core (`sync/`). These are standard algorithms, but the library is in the app and not in iOS.
- SHA-256 for the PKCE challenge of the sign-in and for the names of attachments.
- Security.framework for the keychain.
- No encryption of notes. The encryption crates of the server (`chacha20poly1305`, `argon2`) are not in the app.

Why the key is not `NO`: Apple's table in "Export compliance documentation for encryption" (read on 2026-12-29) has these rows:

- "Your app uses encryption limited to that within the Apple operating system": no documentation.
- An industry-standard algorithm "not provided within the Apple operating system": the French encryption declaration, which "is only required if you're distributing your app on the App Store in France".
- A proprietary algorithm: a US CCATS and the French declaration.

The TLS of chaoz is in the second row. The chalk app, which bundles BoringSSL, answers in the same way.

Answers for each build:

1. Does your app use encryption: yes.
2. Exemptions of Category 5, Part 2: no.
3. Proprietary algorithms, or algorithms that are not accepted as standards: no.
4. Standard encryption algorithms instead of, or in addition to, the encryption within Apple's operating system: yes.

Availability: decision of the owner, 2026-12-29: chaoz is not distributed in France. In the availability settings of App Store Connect, exclude France. Then no document is necessary. Before you add France, file the French declaration and upload it in App Store Connect.

To remove the question for each build, the core must use the TLS of iOS (Security.framework through `native-tls`) in place of rustls. Then the first row applies, and the key can be `NO`.

Sources:

- <https://developer.apple.com/help/app-store-connect/reference/app-information/export-compliance-documentation-for-encryption/>
- <https://developer.apple.com/help/app-store-connect/manage-app-information/overview-of-export-compliance>

## Screenshots

The app targets iPhone and iPad (`TARGETED_DEVICE_FAMILY` is 1,2), so App Store Connect needs one set for each.
Upload the files in the order of their numbers.

| Slot in App Store Connect | Size in pixels | Directory | Files |
|---|---|---|---|
| iPhone with Dynamic Island (medium display) | 1206 by 2622 | `screenshots/iphone-6.3/` | `01-list`, `02-note`, `03-outline`, `04-search` |
| 13-inch iPad displays | 2064 by 2752 | `screenshots/ipad-13/` | `01-note`, `02-outline` |

How the screenshots were made, on 2026-12-29:

- A Debug build of the app ran in the iOS 27.3 Simulator: an iPhone 17 Pro and an iPad Pro 13-inch (M5), in dark appearance, with the status bar set to 9:41 by `xcrun simctl status_bar`.
- The store has the example notes of `docs/screenshots/examples.json`, from `scripts/example-store.py`, copied to `chaoz.db` in the App Group container of the Simulator.
- Launch variables, in Debug builds only (`NotesModel.screenshotScene`): `CHAOZ_SHOT=1` asks for no notification permission, `CHAOZ_SHOT_OPEN=title` opens a note, and `CHAOZ_SHOT_SEARCH=word` shows the search of the sidebar. Give them to `xcrun simctl launch` with the prefix `SIMCTL_CHILD_`.
- The iPad set has no list and no search: in portrait the sidebar covers an empty pane.

## Review

Before you submit:

- Fill in Contact name, phone number, and email address in App Review Information. The notes do not repeat them.
- Choose the processed build, and the release type: manual, automatic, or phased.

Guideline 5.1.1(v): an app that makes accounts must let the user delete the account in the app.
The app makes no account and signs in to no server of the developer, so the rule does not apply. The review notes say so.
