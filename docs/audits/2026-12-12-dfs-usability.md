# Mobile app DFS coverage and usability

Tracked in [#130](https://github.com/nuesslerm/mobile-learning-app/issues/130).

## Recorded usability findings

| User goal | What the run showed | Change and verification |
| --- | --- | --- |
| Start reviewing an Expressions task | The Tamil dock covered the intended tap point on the fourth “Study as flash cards” link. The failed run and screenshot show Library intercepting the tap. Quizlet puts a persistent study action in the set detail. CapWords gives the review its own screen and keeps global navigation clear of the study controls. [Quizlet study set](https://mobbin.com/flows/abcb946e-2734-44ed-b125-978f565a5291?tab=screens) · [CapWords daily review](https://mobbin.com/flows/18f20f06-f2e7-451c-9b26-fed16f5c6fd4?tab=screens) | The Tamil task list now scrolls in the space above the dock. A shorter header keeps the same Expressions link reachable without scrolling. On the iPhone 15 Pro browser frame, the bottom of the link was at 742 CSS pixels and the Library tab started at 777. The same six recorded actions reached the next card and kept its rating controls visible. |
| Draw a handwriting stroke | The longest path from the handwriting fixture left Tamil through the drawer, visited Coding Agent and Dashboards, then scrolled DS Golden Tests. Strict replay detected drift on this detour. The saved final view showed the `sheet-plain` row where a fresh run still exposed the `onboarding` row at the other viewport boundary. | The named handwriting check uses two actions, opening the review and swiping the drawing surface. Its replay confirmed visible guidance after drawing. Preserve the exploratory path and failed check as evidence of a separate scrolling deviation. |
| Recover from a rejected pairing code or an empty workspace list | The onboarding pilot recorded one extra action to return to paste entry and an empty catalog with no visible next step. [Onboarding comparison](./2026-12-11-fuzzer-crawl-onboarding.md) | Retry opens the code field directly, scanner recovery remains available, and the empty list shows guidance and a refresh action. The original and revised recordings preserve the two retry routes. |

The browser DFS flags same-fingerprint actions for review. A gesture that draws on the canvas can produce the same accessibility fingerprint while changing the image, so review before and after frames before classifying a control as a no-op. The handwriting finding compares the stated goal and its completion check with the recorded route. The presence of drawer links alone does not establish a navigation trap.

## Replay evidence

| Check | Evidence |
| --- | --- |
| Tamil flashcard overlap | Original failure `run-cf4f9d651c78224b`, same-build checkpoint replay with browser hit testing `run-f965ed156e963cd5`, revised app layout and same six user actions `run-fad6918c78a5386a`. [Browser hit testing change](https://github.com/nuesslerm/mobile-learning-app/commit/fc6b4f428) |
| Handwriting and scroll drift | Clean drift receipts `run-45a4c0c2a8e6a01f` and `run-016468aa1b106a13`. Named stroke and feedback `run-272ef5123784ddba`. |
| Hosted index readback | The `confirm-review` journey restored one saved action from a downloaded SQLite artifact. Its before and after screenshots matched the archive manifest, and a fresh Chromium replay showed “Review complete.” Replay `run-015f3e3b9bbbdfee`. [SQLite index](https://github.com/nuesslerm/mobile-learning-app/actions/runs/48921173941/artifacts/16594611091) · [Screenshot archive](https://github.com/nuesslerm/mobile-learning-app/actions/runs/48921173941/artifacts/16594566387) |
| Two-build metrics | The same one-action control reached the explicit destination on both builds with zero detours, blocked steps or deviations. Times of 1,231 ms and 1,301 ms are single observations. `run-cdc8d03264b2cb72`. |

Use `wf fuzzer dataset journey` to retrieve named paths by fixture and build. Use `wf fuzzer dataset compare` for step counts, observed durations, detours and deviations. Use `wf fuzzer dataset screenshot` to recover an archived frame from its stored screen fingerprint. Keep the fixture, platform and build identity when comparing captures.

The revised Tamil path was also discovered with DFS, saved to SQLite and replayed from the clean fixture. The six-action replay checked both the next-card count and the visible rating control in 8.15 seconds. The bundle preserves the recording, screen captures, hierarchies and both receipts. `run-29745da80bc3c373`.

## Published onboarding update

The iPhone 17 simulator ran the exact Expo update group below. Its source revision contains the landed onboarding change with no intervening frontend app or library edits. The test drove the invalid-code path, checked that the background paste control was hidden, verified that the scanner remained available, and returned directly to the code field. It paired to a loopback fixture, opened the empty workspace catalog, checked the guidance, and verified that Refresh workspaces made another catalog request. The recording and both screenshots are in `run-cfda2f4867a8622f`. [EAS Update](https://expo.dev/accounts/nuesslerm/projects/mla-tamagui/updates/a7a4b343-49d9-4dd8-9cfe-ad0200977969) · [Hosted publish](https://github.com/nuesslerm/mobile-learning-app/actions/runs/48844764892)
