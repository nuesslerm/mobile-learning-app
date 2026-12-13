# Sidebar DFS checkpoint at 509 replay fingerprints

The sidebar crawl is still running against the fixture export built from `2a492ecd4`. This checkpoint freezes 45 started fixture roots. Each retains its own graph, ordered paths, and settled observations. [Issue #130](https://github.com/nuesslerm/mobile-learning-app/issues/130)

| Measurement | Value |
| --- | ---: |
| Distinct replay fingerprints | 509 |
| Distinct visible hierarchy and app-state signatures | 474 |
| Replay fingerprint and theme combinations | 771 |
| Hierarchy and app-state combinations across themes | 709 |
| Distinct lossless WebP files | 566 |
| SQLite screenshot references | 930 |
| Verified fixture-scoped actions | 2,150 |
| Indexed path steps with both images and hierarchies | 50,986 |
| Recording receipts | 68 |
| Screenshot tar bytes | 47,155,200 |

Replay fingerprints include the set of actions available at each checkpoint. The archive retains one current screenshot per replay fingerprint and theme. Equivalent captures share their WebP bytes through the manifest. The screenshot tar SHA-256 is `a748a383b93f12e1de524388fc8ec6326cac889718115c43e94ef66ff2bc3e14`. Local readback resolved every screenshot reference and both checkpoints of all 50,986 steps. The 82,878,464-byte SQLite index takes 6,744,658 bytes in the staged transport and is verified before it is linked to the hosted archive.

The dashboards test list exposed rows in its accessibility tree while they were still below the viewport. The crawler now defers a row's tap until the rendered target is on screen, preserving its fingerprint and saved paths. In a fresh phone-frame browser, `TestsRow-13` was deferred, entered the viewport after seven swipes, and opened its test detail from the captured interaction. Bundle `run-9b31130d165c16b8`.

The five evidence files were also staged together on the immutable ref for source revision `9793c5701`. The shared state upload of the screenshot tar took four push attempts under concurrent CI writes. Staging with the already-transferred Git objects on the dedicated evidence ref took 7.09 seconds.
