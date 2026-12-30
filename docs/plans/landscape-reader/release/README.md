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
