# Sidebar DFS checkpoint at 834 replay fingerprints

This checkpoint freezes the sidebar browser crawl against the fixture export from `2a492ecd4`. The index includes graphs from 63 fixture roots. Each retains its ordered paths and recorded observations. The live frontier continues to grow as the crawl discovers more actions. [Issue #130](https://github.com/nuesslerm/mobile-learning-app/issues/130)

| Measurement | Value |
| --- | ---: |
| Distinct replay fingerprints | 834 |
| Distinct visible hierarchy and app-state signatures | 760 |
| Replay fingerprints across light and dark themes | 1,269 |
| Distinct lossless WebP files | 902 |
| SQLite screenshot references | 1,466 |
| Indexed path steps with images and hierarchies at both ends | 82,849 |
| Recording receipts | 113 |
| Screenshot tar bytes | 78,632,960 |

Replay fingerprints include the available actions as well as the visible hierarchy and state. Each fingerprint and theme resolves to its latest screenshot, and the archive stores identical WebP files once. Local readback matched all 1,466 references and verified both endpoints of all 82,849 path steps. The screenshot tar SHA-256 is `0f84836f5ae7f05867ef8e08b54032131ff59a4673cbeb9e6bf57b14e0160da4`. The 132,599,808-byte SQLite index compresses to 10,844,056 bytes for staging. The fixture archive includes the sidebar entries, browser reset server, fixture data and journey checks.

From a fresh browser, the sidebar-to-editor route reached the Problem description sheet in five actions. It passed the visible `ProblemDescriptionBody` check on discovery and exact replay. Discovery bundle `run-8721abbe8bf01564`, replay bundle `run-eaa2d3a69ed12fe0`. The viewport fix also reopened 34 old dashboard row attempts in their saved fixture graphs for re-observation. The original failures are retained in the local audit.

The paired light and dark fixtures cover the captured browser states. A later editor diagnostic found that repeatedly inserting the same symbol produced a fresh fingerprint on every edit. Applying the candidate editor text policy to this frozen index reduced the visible hierarchy and state count from 760 to 759. The newly captured diagnostic exercises the effect directly.

A separate local export initialized CanvasKit before loading Victory. A fresh browser displayed the Agents overview and Infrastructure chart canvases and followed the Agents drill-down through plan, unit and run to the fixture run feed. A clean browser with the CanvasKit fetch blocked showed the unavailable message and reached the same run through the accessible chart controls. Bundles `run-89fcbe03b98485cf` and `run-185fd83dfa8ff68b`.
