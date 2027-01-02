# Running the reader inside MLA

The normal application exposes `/reader`. The reader-only configuration starts on the same screen, including on a bare launch. It selects a restricted Expo Router root before Metro builds its context. Full MLA keeps its original route root, drawer, skin switching and native update configuration. The restricted root uses the selected build skin, skips the drawer header adapter and avoids the Tamagui compiler's project-wide source walk. The normal skin still renders the screen.

## Run locally

From `frontend/mla-tamagui` with the workspace toolchain installed, start a separate local Metro for a simulator. Use a free port and leave any full-app server running.

```sh
MLA_ONLY_FEATURE=reader EXPO_NO_TYPESCRIPT_SETUP=1 node_modules/.bin/expo start --localhost --port 8128
```

Omit MLA_ONLY_FEATURE for ordinary MLA. The restricted configuration disables updates and omits the EAS project ID. Use the normal MLA update with initial route `/reader` for phone testing. Do not publish the restricted graph to a full-app channel.

## Verify the app export includes reader changes

The app declares its dependency on `feature-reader` explicitly. Nx can miss the aliased route import and reuse an older app export when only the reader changes. Check a production input from the repository root before publishing.

```sh
pnpm exec nx show target inputs mla-tamagui:export:eas --check frontend/mla-tamagui/features/reader/state/useJournal.ts
```

Confirm that the emitted iOS source map contains the changed reader code and open the exact published group on a simulator. A new group ID alone does not establish that the JavaScript changed.

## Compare exports

Run from the same directory. Use a new output directory per experiment. Run cold comparisons sequentially with other writers to the corresponding Metro cache stopped. Concurrent clearing and writing can make Metro fail with ENOTEMPTY.

```sh
set -e
out=$(mktemp -d "$PWD/../../.context/tmp/reader-build.XXXXXX")
for mode in "" reader; do
  for stage in prod dev; do
    dest="$out/${mode:-full}-$stage"
    mkdir -p "$dest"
    flags=""
    if [ "$stage" = dev ]; then flags="--dev"; fi
    MLA_ONLY_FEATURE=$mode MLA_METRO_GRAPH="$dest/graphs.jsonl" \
      MLA_METRO_TRANSFORMS="$dest/transforms" CI=1 \
      /usr/bin/time -p node_modules/.bin/expo export --platform ios --clear \
        --max-workers 4 --source-maps --output-dir "$dest/dist" ${flags:+--dev}
  done
done
```

The graph hook records one sorted list per serialization, including the terminal DOM graph when present. Union the lists. Count distinct Babel transformer filenames separately. Check every source map for route and feature paths, including any split bundles. Keep raw maps private because they contain source and may contain local configuration. Size is all exported files except maps. This measures JavaScript and assets, including Hermes output in production. It says nothing about native compilation.

The reader guard rejects normal app routes, the full route context and other feature implementations even on cache hits. Shared libraries and the shell's skin provider and empty skin registry are expected. If a necessary provider changes, inspect its transitive imports before updating the guard.

## R1 measurements on the blank screen

Local Mac, Expo 58.0.26, iOS, default skin, four workers, one cold sample per configuration. These timings include machine load and concurrent work. Use module membership as the gate.

| Configuration | Distinct transforms | Graph modules | Output bytes | Wall seconds |
| --- | ---: | ---: | ---: | ---: |
| Full development server, first manifest bundle | 5,842 | 5,996 | 34,993,974 | 38 |
| Reader development server, first manifest bundle | 3,150 | 3,169 | 14,423,110 | 12 |
| Full development export | 6,569 | 6,736 | 84,018,507 | 51.49 |
| Reader development export | 3,849 | 3,944 | 17,102,684 | 13.41 |
| Full production export | 5,783 | 5,933 | 64,220,118 | 53.97 |
| Reader production export | 3,693 | 3,775 | 6,524,486 | 38.36 |

For the server rows, start Expo with a cold cache, request the iOS manifest and fetch its launch asset. Time from process start through the response. This includes no device render. The complete development export also checks modules outside the initial lazy bundle.

In both reader exports, the transform log, serialized graph and emitted maps included ReaderScreen and excluded the full route tree and other feature implementations. The full exports included 666 normal route or other feature paths in the graph, excluding shell skin adapters.

In a disposable copy with file watching enabled, request the same non-lazy iOS development bundle three times. Change an unrelated LeetCode route before the second request and the reader prompt before the third. The graph stayed at 3,948 identical paths. Only the reader edit changed the bundle bytes. The transformer saw the reader twice and the unrelated route zero times. Importing an unrelated app module deliberately then produced HTTP 500 naming that module. A server with watching disabled cannot establish this result.
