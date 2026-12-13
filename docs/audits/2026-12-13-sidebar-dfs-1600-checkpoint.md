# Sidebar DFS checkpoint at 1,741 replay fingerprints

The archive stores the latest screenshot for each fingerprint and theme. Identical encoded images share a tar member. SQLite links recorded paths to their ordered actions, screen fingerprints, screenshots and hierarchies. [Issue #130](https://github.com/nuesslerm/mobile-learning-app/issues/130)

| Measurement | Value |
| --- | ---: |
| Distinct replay fingerprints | 1,741 |
| Fingerprint and theme combinations | 2,679 |
| Distinct lossless WebP files | 2,032 |
| SQLite screenshot references | 2,938 |
| Indexed path steps | 200,832 |
| Recording receipts | 256 |
| Screenshot tar bytes | 179,824,640 (171.49 MiB) |

Local verification resolved screenshot and hierarchy records at both ends of all 200,832 indexed steps. The screenshot tar SHA-256 is `86267b0f346a1a3b3ca02824fc75a9220e5e0797ce6c493eb2c3b4f4acf12c31`. The 310,329,344-byte SQLite index compresses to 25,373,633 bytes. The sidebar crawl still has an eligible frontier.
