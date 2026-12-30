# Landscape reader verification

[Reviewed app revision](https://github.com/nuesslerm/mobile-learning-app/commit/0364c251f2a7b286f64fd86d4409c6b050dc09ab) · [Test cases and device runs](verification.json) · [Metro inventories](metro-inventories.zip)

## What survives a restart

[Watch both paths](resume.mp4). The live RCA walkthrough reopens the nested question at 5/5 with Focus and the optimized parent intact. History shows that selection under Q4. Return to the original path, advance to 2/3 and relaunch. Only the original three questions count there. The recording combines four runs of the minified full MLA build of [the reader change](https://github.com/nuesslerm/mobile-learning-app/commit/386999fdecc19603fa5f9a927d04565f0ab7461d). The intervening Expo Go launch screens are retained.

[Native chat source references](chat-sources.png) · [New question, retry and nested navigation](../live/README.md) · [Figma comparisons](../history/README.md)

All simulator runs use an iPhone 14 Pro, iOS 27.0, landscape 852 × 393 pt and Expo Go 58.0.7. The service and generated examples use synthetic captures. The provider retained the original title “Find the first pair” above a correction asking for all pairs. The explanation and generated code use the correction. The UI preserves the provider’s wording. The attached run summaries are local because the metrics POST returned HTTP 400.

## Automated checks

The mounted /reader flows passed 24/24 on Tamagui and 24/24 on Orca. The normal route suite passed 43/43 across native intent, feature routes and cold deep links. The 47 unit tests cover the reader (36) and the graph guard (11). The earlier live changes also passed 111 RCA service tests and 322 T3 flow tests.

## Cold iOS exports

One fresh export per row from the same tracked revision with four workers, sequential cache clears and source maps enabled. Times include bundling and export on this Mac. They are sensitive to other workloads.

| Export | Unique transforms | Graph modules | Mapped sources | Other graph paths | Bytes excluding maps | Seconds |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Full development | 6,640 | 6,811 | 6,818 | 693 | 84,487,164 | 63.55 |
| Reader development | 4,010 | 4,109 | 4,116 | 0 | 18,330,949 | 14.07 |
| Full production | 5,855 | 6,009 | 5,777 | 689 | 64,512,874 | 111.50 |
| Reader production | 3,855 | 3,941 | 3,788 | 0 | 7,219,674 | 23.71 |

All three inventories include ReaderScreen. Both reader-only builds exclude other routes and feature implementations in all three inventories. The guard permits the shared shell skin adapters. The comparison covers JavaScript and exported assets only. See [reproduction instructions](../build.md).

## Published iOS build

[54-second walkthrough](published.mp4) · [Open the update in Expo Go](https://expo.dev/accounts/nuesslerm/projects/mla-tamagui/updates/2c1cbb0e-fb04-4d5a-a85c-c21ac1e3ab7d)

This is the full MLA staging build on the isolated reader-138 branch with initial route /reader. The restricted export is for measuring isolation. The iOS group served update `01a2c7c5-9951-7995-83eb-f9db4844b169` for `exposdk:58.0.0` with HTTP 200. Its manifest launch hash `rtfe3MBLnGtPE6cBTh59hnO6KLvwegdJidDg0AD6K10` matches the local 19,001,200-byte Hermes asset. The standalone CDN request from curl returned 403. Expo Go opened both links. The six inspected source-map entries matched the reviewed files byte for byte, including journal, problem projection, capture transport, native dependencies, paste control and screen.

The publish used an isolated archive of 0364c251f. Its temporary Git root allowed wf to find the project and has no commit history. The automatic commit field says HEAD. The following dev commit c5f822ad7 removed a redundant duplicate guard in the connection adapter.

| At | What to check | wf run |
| --- | --- | --- |
| 0 s | Cold launch via the published group, resuming Q2. | run-75c1c4417007828f |
| 9 s | Advance, check scoped Sources and open History. | run-4afa32eaf899a552 |
| 18 s | Open the Q4 branch, minimize and inspect the nested indentation menu. | run-e35dd2fe5750a6e3 |
| 27 s | Ask via the live RCA connection why the inner loop starts at i + 1. The existing code stays visible until opening the unread badge. The 1,426-character answer matched chat. | run-47b6fc02bf9ea779 |
| 48 s | Relaunch the explicit /reader link. The live answer returns at 5/5. | run-3efb709d0f078c31 |

The recording joins five consecutive runs. The two launches omit the first 1.15 seconds of the simulator’s portrait home screen. The intervening tap scripts do not reopen the app. A physical iPhone 13 Pro is still required for the separate reach, cutout, final-line and dictation checks.
