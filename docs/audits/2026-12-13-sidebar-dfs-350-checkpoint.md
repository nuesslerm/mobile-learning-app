# Sidebar DFS checkpoint at 355 screen fingerprints

The sidebar crawl is still running against the fixture export built from `2a492ecd4`. This checkpoint freezes 34 started fixture roots. Each retains its own graph, ordered paths, and settled observations. [Issue #130](https://github.com/nuesslerm/mobile-learning-app/issues/130)

| Measurement | Value |
| --- | ---: |
| Distinct settled screen fingerprints | 355 |
| Fingerprint and theme combinations | 533 |
| Distinct lossless WebP files | 411 |
| SQLite screenshot references | 655 |
| Verified fixture-scoped actions | 1,479 |
| Indexed path steps with both images and hierarchies | 34,200 |
| Recording receipts | 43 |
| Screenshot tar bytes | 33,474,560 |

The archive retains a single current screenshot for each fingerprint and theme. Equivalent captures share their WebP bytes through the manifest. The screenshot tar SHA-256 is `073142c005b224fbce5cb51b661c59ccacaef72b7861ae2f2ecf5f229de267a5`. Local readback checked all 655 screenshot references and both checkpoints of all 34,200 steps.

The 55,746,560-byte SQLite index takes 4,573,927 bytes in the staged transport. The workflow expands it and verifies the checksum of the original bytes before publication. A local Git fixture passed with both the plain and compressed transport and rejected modified index contents. The indexed artifacts retain the SQLite query surface and the uncompressed screenshot tar.

The browser fuzzer recorded and replayed a Symbol Bar reorder by targeting a handle inside its named row. The before and after checkpoints confirmed the same relative row positions in discovery and clean replay. Bundle `run-ba31b6c5e8c5ddda`. The outstanding fixture-scoped entries stay in the published index, including blocked and occluded interactions.
