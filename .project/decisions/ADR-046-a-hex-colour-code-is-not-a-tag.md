---
id: ADR-046
title: A hex colour code is not a tag
status: accepted
date: 2026-12-20
tags: [core, web, store]
superseded_by:
files: [core/src/markdown.rs, web/app/src/lib/styler.js, web/app/src/lib/tagline.js]
---

## Context
ADR-021 makes each '#' word that starts with a letter or digit a tag. AI agents write colour codes such as #E05252 or #141414 into notes (logo palettes, themes). Each became a tag, and the sidebar filled with tags such as 141414 and C9AEC0.

## Decision
This amends the tag rule of ADR-021; the rest of ADR-021 stays. A word after '#' of 6 or 8 hex digits (#E05252, #141414, #141414cc), or of 3 or 4 hex digits with at least one letter (#fff, #1f2a), is a colour, not a tag. #2027 and #123 stay tags. The core scan (markdown.rs is_colour), the editor styler and the tag line use the same rule. The meta value 'derived' goes to 2, so each store derives its tags again at open.

## Consequences
A tag of exactly 6 or 8 digits, such as a ticket #123456, is no longer a tag; #13857, #2027 and #123 stay tags. The guide asks agents to put colour codes and other '#' values that are not tags in backticks. A later change of the tag rule raises 'derived' again.
