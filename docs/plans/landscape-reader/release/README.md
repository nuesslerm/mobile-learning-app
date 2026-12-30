# Landscape reader verification

[Reviewed app revision](https://github.com/nuesslerm/mobile-learning-app/commit/43567a6c16735bbd08293d5f281de7192e2b15b6) · [Test cases and device runs](verification.json) · [Metro inventories](metro-inventories.zip)

## What survives a restart

[Watch both paths](resume.mp4). The live RCA walkthrough reopens the nested question at 5/5 with Focus and the optimized parent intact. History shows that selection under Q4. Return to the original path, advance to 2/3 and relaunch. Only the original three questions count there. The recording combines four runs of the minified full MLA build of [the reader change](https://github.com/nuesslerm/mobile-learning-app/commit/386999fdecc19603fa5f9a927d04565f0ab7461d). The intervening Expo Go launch screens are retained.

[Native chat source references](chat-sources.png) · [New question, retry and nested navigation](../live/README.md) · [Figma comparisons](../history/README.md)

The iPhone 14 Pro Simulator runs iOS 27.0 and Expo Go 58.0.7. The reader runs in landscape at 852 × 393 pt. The regular editor and chat use their own orientation. The service and generated examples use synthetic captures. The provider retained the original title “Find the first pair” above a correction asking for all pairs. The explanation and generated code use the correction. The UI preserves the provider’s wording. The attached run summaries are local because the metrics POST returned HTTP 400.

## Automated checks

The mounted /reader flows passed 24/24 on Tamagui and 24/24 on Orca. The normal route suite passed 43/43 across native intent, feature routes and cold deep links. The 59 unit tests cover the reader (36), graph guard (11) and initial URL fallback (12). The earlier live changes also passed 111 RCA service tests and 322 T3 flow tests.

## Cold iOS exports

One fresh export per row from the same tracked revision with four workers, sequential cache clears and source maps enabled. Times include bundling and export on this Mac. They are sensitive to other workloads.

| Export | Unique transforms | Graph modules | Mapped sources | Other graph paths | Bytes excluding maps | Seconds |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Full development | 6,640 | 6,811 | 6,818 | 693 | 84,481,555 | 49.09 |
| Reader development | 4,010 | 4,109 | 4,116 | 0 | 18,325,253 | 13.72 |
| Full production | 5,855 | 6,009 | 5,777 | 689 | 64,514,086 | 72.68 |
| Reader production | 3,855 | 3,941 | 3,788 | 0 | 7,219,666 | 21.78 |

All three inventories include ReaderScreen. Both reader-only builds exclude other routes and feature implementations in all three inventories. The guard permits the shared shell skin adapters. The comparison covers JavaScript and exported assets only. See [reproduction instructions](../build.md).

## Development server

From the same isolated copy of `frontend/mla-tamagui`, run the two modes sequentially. Use a fresh directory for each inventory. Measure from starting Metro to receiving the last byte of the iOS launch bundle. This measures the first bundle request, excluding app rendering. Each row represents one cold start.

```sh
# Set mode to reader, then repeat with mode empty. Use ports 8176 and 8177 respectively.
MLA_ONLY_FEATURE="$mode" MLA_METRO_GRAPH="$out/graphs.jsonl" \
  MLA_METRO_TRANSFORMS="$out/transforms" EXPO_PUBLIC_BUOY=off EXPO_NO_TYPESCRIPT_SETUP=1 \
  node_modules/.bin/expo start --clear --localhost --port "$port" --max-workers 4
# In another terminal, with the same port
url=$(curl -fsS -H 'expo-platform: ios' -H 'Accept: application/expo+json' \
  "http://127.0.0.1:$port/" | jq -r '.launchAsset.url')
curl -fsS "$url" -o "$out/ios.bundle"
```

| First iOS request | Unique transforms | Graph modules | Bundle bytes | Seconds |
| --- | ---: | ---: | ---: | ---: |
| Full | 5,914 | 6,072 | 35,448,288 | 23.64 |
| Reader | 3,312 | 3,335 | 15,620,336 | 11.22 |

For the warm check, request the reader bundle with `lazy=false` and `hot=false`. The three rows in `startup/reader/warm.json` give the bundle SHA-256, module count, sorted graph SHA-256 and presence of the reader probe. The baseline and an edit to `app/leetcode/[id].tsx` produced identical bytes. Metro never transformed that route. A label change in ReaderScreen changed the bundle and preserved the 4,109-module graph. Importing the editor from ReaderScreen in the disposable copy then triggered HTTP 500 and the guard named the unrelated module. Both files were restored before publishing.

## Published iOS build

[Reader walkthrough](published.mp4) · [Correction and relaunch](correction.mp4) · [Cold editor and chat launches](native.mp4) · [Open the update in Expo Go](https://expo.dev/accounts/nuesslerm/projects/mla-tamagui/updates/3ac9a20e-0593-43de-90da-ac4eb513c8d0) · [Hosted checks](https://github.com/nuesslerm/mobile-learning-app/actions/runs/52794040176)

The dedicated `reader-138` update uses full MLA with `/reader` as its initial route. The restricted export measures isolation. The iOS group served update `01a2c7d5-6105-75a4-8b7e-5c4a4ae83295` for `exposdk:58.0.0` with HTTP 200. Its manifest launch hash `6ydolDceelDc0TO0rIqAUVKieyzjlyV2P4wORd62wWQ` matches the local 19,004,540-byte Hermes asset. The eight source-map entries listed in the report matched the reviewed files byte for byte, including the app root and launch fallback.

The export used an isolated copy of the app at 43567a6c1. Its temporary Git root has no history, so EAS reports HEAD. The update message includes the revision. The launch tests opened the exact published group in Expo Go. On a cold iOS start Expo could return an empty URL while React Native still held the explicit route. The fallback handles that case. The ordinary editor and chat links must take precedence over the preview's default route.

The live service used synthetic captures. On Q6 the provider described a list of matching indices and quadratic output space while the inherited Python function returns a count. Both surfaces received the same answer. Q7 explicitly corrected the mismatch. The resulting answer includes both code formats, three matching pairs, an integer result of 3, quadratic time and constant extra space. The correction creates a new entry. It does not repair Q6 or guarantee correct future generations.

| Clip | Time | What to check | wf run |
| --- | ---: | --- | --- |
| Reader | 0 s | Bare launch restores the previous answer at 5/5. | run-2bd5abdb3921f177 |
| Reader | 10 s | Open Sources, History, Code and the indentation submenu. | run-2b15565e9926e6ec |
| Reader | 24 s | A live follow-up arrives. Code stays visible until opening the badge. The 1,022-character answer matches chat. | run-d6cc2dea82f847f2 |
| Reader | 47 s | Explicit /reader launch restores Q6. | run-07fc98e2e999212d |
| Correction | 0 s | Minimize the Q6 explanation. | run-cdce1e0496a78710 |
| Correction | 2 s | Open the new answer at 7/7. Its 1,543 characters match chat. | run-0f9edd9654b7a7b8 |
| Correction | 29 s | Scroll to complexity and check the selected branch in History. | run-453ff1570ffec349 |
| Correction | 35 s | Relaunch the explicit /reader link and recover Q7. | run-e910816e84b7aee7 |
| Native | 0 s | Open /leetcode/two-sum. | run-ba4a2181d433553b |
| Native | 12 s | Open the linked /coding-agent thread directly. | run-21d05a17bee910ef |

Each film joins consecutive simulator clips and holds each final frame briefly. Cold launches omit the first 1.15 seconds of the simulator home screen. A separate physical iPhone 13 Pro walkthrough remains necessary for reach, first taps, cutouts, final lines and dictation.
