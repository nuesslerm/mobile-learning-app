# R1 · Cold launch

[Reader change](https://github.com/nuesslerm/mobile-learning-app/commit/6f91474c807baeab36047cb7528d12314755a64f) · [iOS preview](https://expo.dev/accounts/nuesslerm/projects/mla-tamagui/updates/b431a050-05ef-46db-83bb-f2bf9e206a2c) · [Six run reports](report.json)

All six launches reached the same empty reader on the iPhone 14 Pro simulator, iOS 27.0, Expo Go 58.0.7, landscape 852 × 393 pt. No account, journal or capture was supplied. Each run relaunched Expo Go, waited for the reader background, recorded the prompt, tapped the plus once and checked the landscape window and both the pairing and demo controls through XCTest. The recordings start at the launch transition and hold the final frame. The times in the report include harness overhead.

| Launch | Runs | Recording |
| --- | ---: | --- |
| Full MLA, initial route `/reader` | 1 | [Normal](normal.mp4) |
| `MLA_ONLY_FEATURE=reader`, bare | 1 | [Restricted](restricted.mp4) |
| Expo update, bare group | 2 | [Bare](eas-bare.mp4) |
| Same update with `/--/reader` | 2 | [Explicit](eas-explicit.mp4) |

The two local production-mode Metro servers were warm. The app started cold. Both local runs used d9614c485, which includes the reader change. The published full MLA bundle came from a source archive of 6f91474c8. Its map contains the new launcher, route anchor and reader. The EAS CLI prefixed its JSON with a Git-root warning in the archive. I checked the group in its raw output and verified that the update service returned HTTP 200 with that group and update 01a2c763-85d8-716e-bc2e-bcf97f39a26a. The harness checkout had advanced by the time the simulator opened the update.

## Visual comparison

[Blank reference](https://www.figma.com/design/mCQnyUa9Fg0embQ1H1ls49/?node-id=404-24950) on the left, published build on the right. Each point occupies one pixel. The six simulator images match at this scale. The Dynamic Island replaces the illustrated notch. The button follows the lower right inset. Its center is about 3 pt lower and the system type makes the prompt narrower. The app shows no drawer, Library, preselected example or extra action.

![Start prompt at the same scale](blank.png)

## Diagnosis and limits

A bare update can reach Router with an empty path before the native-intent rewrite runs. Mounting Library and scheduling a redirect on the next animation frame exposed the wrong screen. The preview now seeds the reader before the drawer mounts. Explicit app links keep their destinations. The earlier History update also produced a black screen. An empty accessibility tree from the original driver occurred on working screens too. The new runs confirm paint and interactivity independently. They do not establish that the redirect caused every earlier black screen.

43 navigation flow checks and 11 route guard unit checks passed, along with type and lint checks. The [reader-only production inventories](reader-inventories.zip) include ReaderScreen in all three lists and exclude other route roots and unrelated features. The two shell skin adapters remain. A cold four-worker export took 39.88 seconds with 3,850 transforms, 3,936 graph modules, 3,783 map sources and 7,201,898 bytes excluding maps. See the [build procedure](../build.md).

The harness produced local reports. The separate test metrics endpoint returned HTTP 400, so the attached report includes the outcomes and run IDs directly. The first [CI run](https://github.com/nuesslerm/mobile-learning-app/actions/runs/52770038909) was superseded. The final integrated CI check belongs to R6a.
