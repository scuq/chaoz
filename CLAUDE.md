# chaoz

## Project memory

Project knowledge is in `.project/`. Below, `pmm` means `python3 .project/pmm`.
Query and change the records only through pmm. Read a file in `.project/`
directly only when pmm cannot answer.

- Start: `pmm brief ID --files`, one call; words of the title work instead
  of the id. It returns the record, its decisions, phase, related records,
  the focus, and the files to read with their contents. Do not search for
  the record or read those files again.
- Then make every edit, code and docs alike, in one call before you run
  anything. README changes belong in that same call.
- Finish a feature: `pmm done ID "acceptance text"`, one call. It runs the
  tests, writes Acceptance, sets done, runs check and commits as "ID: title".
- No record id yet: `pmm status`, then `pmm search TERM` or `pmm list`.
- The next planned task: `pmm focus`. Switch: `pmm focus ID`. `done` moves
  the focus to the first id under Next by itself.
- A file that brief did not name: `pmm about PATH` before you change it.
- New knowledge: run `pmm where WORDS` first, then the create command it
  prints. pmm decides the place. Do not choose or create a file yourself.
- Frontmatter: `pmm set ID key=value`. Body text: `pmm write ID Section "text"`.
  Do not edit record files by hand.
- Other commits: `pmm check` first. Commits of a record: `pmm log ID`.

Rules
- Put the record id in each commit message that works on it: "F012: add login form".
- A feature names the files it touches: `pmm set F012 files=src/a.py,src/b/`.
- A feature is done only when its Acceptance section is written and met.
- Record a decision only when it changes future work. Fill Context, Decision
  and Consequences. Never edit an accepted decision; supersede it.
- Keep NOW.md under 40 lines. No session journal. Git holds the history.
- When the work is done, report in at most three lines.
- Clean up build output when a task is done, so it does not fill the disk:
  `cargo clean`, `rm -rf app/*/.build`, `rm -rf "$TMPDIR"/chaoz-ios-*`,
  the chaoz folders in ~/Library/Developer/Xcode/DerivedData, and
  `xcrun simctl delete unavailable`. Keep web/*/node_modules. Do not clean
  while a build or test that you started still runs.
- CHANGELOG.md: each change that a user notices gets a bullet under
  `## Unreleased` (`### Added`, `### Changed`, `### Fixed`), made in the same
  call as the code, so that `pmm done` commits it with the feature. Write it
  for a user, in the scraibe standard: what the user can do now, or what went
  wrong before and no longer does. No record ids, file names, or symbol
  names. Skip refactors, tests, docs, and build plumbing; add a bullet when
  in doubt. Never write a version heading outside a release.
- A release, only when the user asks for one:
  1. Read `## Unreleased`. If it is empty, stop and say so.
  2. For each part with changes since its last tag (`git log PART-vX.Y.Z..HEAD`
     on its paths: app = app/, server = server/ and web/, core = the crates of
     scripts/version.py), run `scripts/version.py bump PART patch`, or minor
     for a break of its interface (ADR-032). The iOS app has the app version.
  3. Rename `## Unreleased` to `## app X.Y.Z, server X.Y.Z, core X.Y.Z — D Month
     YYYY — theme`, only with the released parts. The theme is a short phrase
     from the bullets. Same-day releases on one theme: ask to fold them into one.
  4. `pmm check`, then commit CHANGELOG.md, the version files, and Cargo.lock as
     "Release: app X.Y.Z, server X.Y.Z, core X.Y.Z".
  5. Push only after the user says so. The workflows on main make the tags, the
     image, and the GitHub release of the app with the section of the
     changelog. `scripts/build-ios.sh` uploads the iOS build to TestFlight.
- Single words from the user: "next" means run `pmm brief --files` and do
  that task. "done" means `pmm done ID`. "status" means `pmm board`.
