# Sidebar DFS checkpoint at 3,736 replay fingerprints

The archive stores the latest screenshot for each fingerprint and theme. Identical encoded images share a tar member. SQLite links recorded paths to their ordered actions, screenshots and hierarchies. [Issue #130](https://github.com/nuesslerm/mobile-learning-app/issues/130)

| Measurement | Value |
| --- | ---: |
| Distinct replay fingerprints | 3,736 |
| Fingerprint and theme combinations | 6,035 |
| Distinct lossless WebP files | 4,837 |
| SQLite screenshot references | 6,693 |
| Indexed path steps | 503,506 |
| Recording receipts | 801 |
| Screenshot tar bytes | 436,131,840 (415.93 MiB) |

Local verification resolved screenshots and hierarchies at both ends of all 503,506 indexed steps. Tar SHA-256 `a9c3f8497271557a8635a4f6a77f3df21b3c1cc826c1bb68af37cb4b51ae3b7a`.

Decoded 10 sampled lossless WebP files across light and dark fixtures. Every RGBA value matched its source PNG. The sample used 51.0% fewer image bytes.

Both themes replayed the saved-list cover journey from the normal web export and verified the cover and problem membership after reloading the app. This bundle also contains the recovered Dashboard test-detail scroll, Tamil template strokes, and Coding Agent dock transitions. The broader DFS still has an eligible frontier. [Web cover picker](https://github.com/nuesslerm/mobile-learning-app/commit/769468ad29d576a215f8a45c8011dfb93061eb62)

## Interim checkpoint at 5,275 replay fingerprints

The crawl froze 429 graphs at 2026-12-13 12:30 UTC. The sidebar frontier was still active at the cutoff.

| Measurement | Value |
| --- | ---: |
| Distinct replay fingerprints | 5,275 |
| Fingerprint and theme combinations | 8,466 |
| Distinct lossless WebP files | 7,196 |
| SQLite screenshot references | 9,301 |
| Indexed path steps | 939,815 |
| Recording receipts | 1,240 |
| Screenshot tar bytes | 666,019,840 (635.17 MiB) |

The archive verifier matched every manifest hash and dimension. SQLite integrity and foreign-key checks passed, and both endpoints of all 939,815 saved steps resolve a screenshot and a hierarchy. Tar SHA-256 `2da998c84b90711eb1fb59f5e4a5ff30578539562ebb91c08b18f528c0afbf6f`.
