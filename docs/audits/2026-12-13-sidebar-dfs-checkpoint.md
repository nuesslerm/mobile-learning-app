# Sidebar DFS progress checkpoint

The archive snapshots a running, sidebar-first DFS of the mobile app in iPhone 15 Pro browser frames. The fixture export uses app source `2a492ecd4`, synthetic Library account data, empty and populated paired desktops, and loopback dashboard reports. The crawler continues from its persisted frontier across light and dark variants. [Issue #130](https://github.com/nuesslerm/mobile-learning-app/issues/130)

| Measurement | Value |
| --- | ---: |
| Started fixture roots in this checkpoint | 26 |
| Distinct settled screen fingerprints | 219 |
| Fingerprint and visual-variant combinations | 319 |
| SQLite screenshot references | 358 |
| Distinct lossless WebP files | 275 |
| Indexed path steps with both images and hierarchies | 15,294 |
| Tar bytes | 23,828,480 |

The archive chooses one current screenshot per fingerprint and visual variant. Equivalent fixtures retain their SQLite references and point at the same image bytes. All 358 snapshots have a screenshot. Local archive verification checked every member's dimensions and SHA-256. The tar digest is `6913c07cc7f04a6c8dbacd27106dc07c40fe099d12c1bbcc701b82bde0046b66`.

The actual sidebar taps reached all seven destinations and both footer shortcuts. The Settings and Dashboards branches now include known clickable rows missing from accessibility-only discovery. Named browser replays cover a guided Tamil writing attempt, a Tamil search result and empty result, and workspace filtering. The native simulator screenshots and recordings are tracked in the issue. The crawl continues through the remaining eligible actions.
