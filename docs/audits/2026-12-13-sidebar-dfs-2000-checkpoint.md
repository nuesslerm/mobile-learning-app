# Sidebar DFS checkpoint at 2,161 replay fingerprints

The archive stores the latest screenshot for each fingerprint and theme. Identical encoded images share a tar member. SQLite links recorded paths to their ordered actions, screen fingerprints, screenshots and hierarchies. [Issue #130](https://github.com/nuesslerm/mobile-learning-app/issues/130)

| Measurement | Value |
| --- | ---: |
| Distinct replay fingerprints | 2,161 |
| Fingerprint and theme combinations | 3,364 |
| Distinct lossless WebP files | 2,557 |
| SQLite screenshot references | 3,650 |
| Indexed path steps | 280,116 |
| Recording receipts | 322 |
| Screenshot tar bytes | 225,955,840 (215.49 MiB) |

Local verification resolved screenshot and hierarchy records at both ends of all 280,116 indexed steps. The screenshot tar SHA-256 is `4b5c6752f9e6cefb4d9f2f0cc663d3ce93a588249c7111ed60bf5f7a921382a4`. The 430,194,688-byte SQLite index compresses to 35,497,246 bytes. The sidebar crawl still has an eligible frontier.

Eight historical snapshots contain only a route marker. Five are from Agents and three are from Infrastructure on the pre-fix export. The automatic Infrastructure readback can verify bytes and decoding. The visual check of a rendered screen uses the QR-to-workspace journey. The corrected Infrastructure fixture is recorded separately as `run-cac197310a90d78f`.
