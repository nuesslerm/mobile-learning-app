# Record a mobile run and replay it with the server stopped

`wf mimic proxy record` keeps what a client and its server said as a cassette set, with every credential replaced by a fixture value. `wf mimic proxy replay` answers the unmodified client from that set, with no server. This runbook records the T3 Code iOS app opening a fixture chat against the pinned T3 server, stops the server and opens the chat again through the replay. To read the shape of the traffic instead, use [the shape trace](observe-the-native-t3-mobile-app.md).

Verified on 26 Nov 2026 with T3 Code 2.3.0 on an iPhone 18 Pro Max simulator (iOS 27.0) and T3 0.1.9: the [recorded set](../plans/orca-mobile-interface/reference/t3/native-open-chat/) is the result.

## 1. A simulator of its own

The reference simulator `rca` is only read. The new one takes its model, runtime and the named apps.

```sh
wf test prepare-ios --fresh mimic-proxy --apps-from rca \
  --app com.t3tools.t3code --app com.stably.orca.mobile --app host.exp.Exponent \
  --scheme t3code=com.t3tools.t3code
```

The command prints the simulator's `udid`. The device verbs below need `WF_IDB_PYTHON` (the Python that holds fb-idb) and `WF_IOS_APP_ID=com.t3tools.t3code`.

On a fresh iOS 27.0 simulator, idb can return a single row with no accessible role
and zero bounds. `wf ios hierarchy` reports that state explicitly. Use Appium
with the local XCUITest server for selector reads and taps. Set
`WF_IOS_APP_ID=com.t3tools.t3code` and select the `mimic-proxy` simulator.

```sh
wf ios hierarchy --driver appium --device <udid>
wf ios tap-on "Add environment" --driver appium --device <udid>
wf ios hierarchy --driver appium --device <udid>
```

The second read shows the `Address` and `Code` fields.


## 2. A reference with synthetic state

Start the T3 distribution of [the pin](../../tooling/t3-conformance/t3-pin.json) on loopback with its own state directory, an isolated `HOME`, a fixture Git repository and a `PATH` whose `claude`, `codex` and `opencode` answer a version query and nothing else. No provider is reached: a turn fails at once and the chat shows the user's message and the provider error. Create one project for the repository, one thread and one message over the orchestration socket (`projects.mutate`, then `orchestration.dispatchCommand` with `thread.create` and `message.dispatch`).

Use made-up text and a made-up repository only. The set is published.

## 3. Record

```sh
wf mimic proxy record --set <set-dir> --upstream http://127.0.0.1:18598 \
  --listen 127.0.0.1:18599 --preset t3 --mask "<reference-dir>=/fixture/reference" \
  --trace /tmp/t3-open-chat.shape.jsonl --duration 900
```

A `<set-dir>/mimic.toml` written before the run stamps the set as a recording of the pin:

```toml
rules = "rules.json"

[reference]
name = "t3"
driver = "wire"
pin = "<path to>/tooling/t3-conformance/t3-pin.json"
version_pointer = "/version"
commit_pointer = "/commit"

[proxy.replay]
ignore_keys = ["httpSnapshotFallback", "afterSequence"]
```

Pair the app with the **proxy address**: in T3 Code open Add environment, enter `127.0.0.1:18599` and a code from `t3 pair --base-dir <state>`. The simulator reaches the Mac's loopback. Then open the chat. Stop the recorder with SIGTERM or let the duration run out; it prints what it wrote and how many fixture values stand in for credentials.

The fresh simulator may expose no accessibility tree to `wf ios`. Taps by point work (`wf ios tap-on --point X,Y`), and `wf ios input-text` types into the focused field.

Check before publishing: `wf mimic verify <set-dir>` is `ok` with `kind: recorded`, and a search of `interactions.jsonl` for the host name, the user name and the workspace path finds nothing. The recorder masks the home and temp directory, the host and user name and tailnet names by itself; `--mask` adds the rest.

## 4. Replay with the server stopped

Stop the reference. Then:

```sh
WF_TEST_OUTPUT_DIR=/tmp/out wf mimic proxy replay <set-dir> --listen 127.0.0.1:18599 \
  --mask "<reference-dir>=/fixture/reference" --suite wf-mimic-proxy-t3-native --duration 900
wf ios open-link "t3code://" --relaunch --device <udid>
```

Open the chat again. The same messages appear and the header shows no reconnect. Stop the replay and read its output: `ok: true`, `upstream_connections: 0`, `mismatch_count: 0`. `--mask` is needed on the machine that recorded, because the app still holds real paths from the recorded run; on another machine the app only ever sees fixture values.

When the app asks for something the set does not have, the replay closes that socket with code 1011 (or answers 502), exits 1 and names the route or RPC method, the nearest recording (`interactions.jsonl:<line>`, step) and the fields that differ. Two kinds of difference are normal for an unmodified client and are settled in the set, not in the client: a key it sends only on some runs goes into `[proxy.replay] ignore_keys`, and an id or time it makes up is masked by a rule in `rules.json`.

The pinned T3 sets opt in to rebasing `expiresAt` and `nextExpiresAt` in JSON replies. The replay shifts those absolute times by the age of the recording. This preserves how much time remained at capture. The OAuth `expires_in` duration keeps its original value.

### Record and replay from an unpaired client

Reinstalling T3 Code leaves its pairing in the simulator keychain. Clear the keychain only on the disposable target before each side of this journey. Stop any existing Appium session for the target first. The source simulator `rca` is read for the app bundle.

```sh
wf test prepare-ios --fresh mimic-proxy --apps-from rca \
  --app com.t3tools.t3code --reset com.t3tools.t3code \
  --scheme t3code=com.t3tools.t3code --clear-keychain
```

Start recording before tapping **Add environment**. Verify the app says **No environments connected**, then enter the proxy address and a fresh pairing grant from the pinned reference. Tap **Chats** and open `Mimic fixture chat`. In the accessibility tree its label can include status text after the title. Verify the seeded message `MIMIC_PAIRING_FIXTURE_MESSAGE` inside the chat.

For replay, stop the reference and verify its loopback port is closed. Clear the disposable target again, listen on the same proxy address, and enter a synthetic code such as `TESTPAIR109X`. Replay answers the recorded OAuth token exchange by matching the form and replacing the grant with its fixture value. Open the same chat and verify the same message. Compare the replay report with the UI assertions and check for zero upstream connections and mismatches.

A clean pairing changes T3 Code's `clientDevice` hash. The pairing cassette marks that field for redaction in its own rules so socket matching tolerates a newly paired device. The other query parameters keep their original matching rules. Keep the original grant and any unsanitized device report private.

### Build T3 Code for a clean macOS runner

Build the production variant of T3 Code 2.3.0 from upstream commit `24e77473ecf41bc1f7142529c7911c1c1aae1d76` with Node 26.12.1, pnpm 12.14.0 and Xcode 27. Use a disposable copy of the source. The commands below run from the checkout root.

```sh
pnpm install --frozen-lockfile --filter=@t3tools/mobile...
cd -P apps/mobile
export APP_VARIANT=production EXPO_NO_GIT_STATUS=1 T3CODE_MOBILE_UPDATES_ENABLED=0
pnpm exec expo prebuild --platform ios --no-install
mobile_root=$(pwd -P)
cd ios
pod install
xcodebuild -workspace T3Code.xcworkspace -scheme T3Code -configuration Release \
  -destination 'generic/platform=iOS Simulator' -derivedDataPath "$build_dir" \
  ARCHS=arm64 ONLY_ACTIVE_ARCH=NO PROJECT_ROOT="$mobile_root" build
```

Set `build_dir` to a writable temporary directory. `PROJECT_ROOT` needs the canonical path because the ExpoWidgets build uses it to generate absolute Metro imports. Verify `Build/Products/Release-iphonesimulator/T3Code.app` identifies itself as `com.t3tools.t3code` version 2.3.0 for `iPhoneSimulator`. Give the local Appium server the path as an `appium:app` default capability. Target a fresh simulator with the `t3code` scheme approved.

Record a new fixture for this build. Its `subscribeServerConfig` request omits `providerCatalogDigests` and `providerStatusDeltas`, which appear in the recording from the previously installed build. Use a disposable home and configuration directory for the reference server, with synthetic state and the provider stubs. The clean source-built app paired against the pinned T3 0.1.9 server and opened the seeded message. Emptying its keychain and replaying the new recording with the reference stopped matched six HTTP requests and 22 WebSocket requests with zero mismatches and upstream connections.

### Publish the native run evidence

Use the simulator recording and report for each side of the journey. Inspect the video before publishing. Mask the local host label in the chat header and remove any private path or device identifier in the report. Keep the raw captures private. Publish from the sanitized copies.

```sh
wf test publish "$record_evidence" --ran-on disposable-ios-simulator
wf test publish "$replay_evidence" --ran-on disposable-ios-simulator
```

Check each bundle's `readBack.ok` and verify it contains the video and passing report. The native pairing fixture's record and offline replay assertions took 10.4 s and 10.3 s. The recordings show the seeded message after the chat opens. The reference fixture carries an expected provider-authentication error because its scripted provider has no login. The videos start after pairing and show the app opening the existing message. The hosted RCA integration emits its own comparison reports and traces.

### Compare the reconnect recording with RCA

Run the `native_reconnect_check_names_rca_differences_and_the_changed_reply` integration case in `t3-serve`. It starts a disposable RCA service and executor, starts the T3 gateway against that service, seeds the fixture project, thread and message, and mints a session. Mimic binds the reconnect cassette's bearer to the session in the checker process. The credential stays out of the report.

The full reconnect comparison reports the first differing route and its cassette location. Against the seeded RCA stack, `GET /.well-known/t3/environment` returned `capabilities.attachmentUploads: false`. The native reference returned `true` on line 1. The negative control changes the expected `orchestration.subscribeThread` reply in a temporary cassette and verifies that the socket comparison flags it. Both checks emit a report and trace under `WF_TEST_OUTPUT_DIR` when set.

## 5. A client that takes no server address: the explicit proxy

When the app cannot be pointed at a server address, use `--allow-host` with explicit fixture hosts. Configure the disposable client to use the listener as its HTTP and HTTPS proxy.

```sh
scratch=$(mktemp -d)
wf mimic proxy record --set <set-dir> --allow-host api.fixture.test --ca-out "$scratch/record.pem" \
  --listen 127.0.0.1:18700 --ready "$scratch/record.json" --duration 300
wf mimic proxy replay <set-dir> --allow-host api.fixture.test --ca-out "$scratch/replay.pem" \
  --listen 127.0.0.1:18700 --ready "$scratch/replay.json"
```

1. Read `listen` and `enrollment` from the active verb's ready file or startup message. Open `enrollment.url` directly on a client that can reach the listener. The download is the public DER certificate. To verify it before installation, prefix the output of `shasum -a 256 mimic-ca.cer` with `sha256:` and compare it with `enrollment.fingerprint`. A client that takes a PEM trust bundle can use the file written to `--ca-out`.
2. Install the certificate on the disposable client and trust it for server authentication. On iOS, use Safari to download the certificate and install it under **Settings → General → VPN & Device Management**, then enable full trust for the corresponding CA under **Settings → General → About → Certificate Trust Settings**. [Apple’s certificate trust instructions](https://support.apple.com/en-us/102390) · [mitmproxy onboarding instructions](https://github.com/mitmproxy/mitmproxy/blob/main/mitmproxy/addons/onboardingapp/templates/index.html)
3. Exercise the fixture routes. Stop the recording, remove its CA, then stop the upstream and start the replay. Download and trust the replay's new CA. Repeat the same HTTPS and WebSocket operations and check for zero upstream connections and mismatches.
4. Restore the client's previous proxy settings and remove the replay CA. On iOS, remove the installed certificate profile under **Settings → General → VPN & Device Management**. Verify the client no longer accepts a new connection under that CA. Remove the downloaded certificate and temporary ready files.

The key stays in Mimic's process. `gaps.intercepted` counts approved connections the proxy read. `tunnelled` counts connections it passed through unread during recording. `refused` counts unapproved connections blocked during replay. `rejected_ca` reports client handshake failures such as missing trust or certificate pinning. `unsupported_alpn` includes clients offering only HTTP/2. `never_seen` lists approved hosts the proxy did not observe. The proxy reads HTTP/1.1 and WebSocket over HTTP/1.1.

### Manage a simulator session with Mimic

Run `wf mimic setup` on the Mac before the first managed simulator capture. It installs both the transparent desktop helper and the managed simulator helper with one administrator authorization. Use `wf mimic proxy setup` when you only need the simulator helper. The default `wifi` selects the macOS Wi-Fi service. Pass `--service <name>` if the simulator uses a different network service. Setup asks for administrator authentication once for the current account and scopes the helper to that service. On a GitHub-hosted macOS runner with sudo access, pass `--noninteractive` in the job that uses managed capture.

#### Permissions granted by setup

- **Managed simulator proxy.** The helper can point HTTP and HTTPS proxy settings on the selected Mac network service at a loopback listener or restore the original settings from its root-owned journal.
- **Transparent desktop proxy.** The helper can add a temporary loopback alias and a PF redirect between local TCP ports. It removes both when the lease ends.

Setup previews those scopes before asking for the administrator password. It then traces the installed files, validates each sudoers file, and prints each exact passwordless rule after installing it. The preview and trace go to stderr. Stdout carries the final JSON result.

Pass `--device <UDID> --proxy-service wifi --allow-host-proxy` to explicit record or replay on Wi-Fi. Use the same name you chose at setup for a custom service. The installed helper applies loopback settings and keeps the original HTTP and HTTPS settings in a protected journal. The per-user journal under `$XDG_STATE_HOME/wf/mimic-proxy` (default `~/.local/state/wf/mimic-proxy`) tracks simulator trust and recovery. The ready file is written after both are configured. Complete any active session before installing or changing the selected service.

A normal exit, SIGINT or SIGTERM restores the proxy and removes the newly installed CA. Removing the root restarts a booted simulator so the trust daemon reloads the store. Following a hard kill, run the following with the same state directory, simulator and network service.

```sh
wf mimic proxy restore --device <UDID> --proxy-service <Mac-service> --allow-host-proxy
```

Check `restored` and verify that `wf ios proxy get` returns the same result as before. `wf ios trust get --device <UDID> --fingerprint <sha256:fingerprint>` reports whether the session root is still installed. If restoration fails, the journal stays on disk for another attempt. A journal is bound to one target and a running session holds its lock.

The managed simulator listener is loopback-only. The disposable HTTPS and WebSocket client covers enrollment and replay. The managed session flow covers signal handling and crash recovery against a device double. The simulator CA command was also exercised on a fresh iOS simulator. Physical-iPhone proxy setup is a separate checkpoint.

The desktop transparent loopback helper also redirected Safari on a fresh iOS 27 simulator. Safari kept its original local URL and received the test response from the redirected listener. A separate loopback listener stayed direct. Closing the lease restored the original response. On the same simulator, `wf ios proxy get` read the Wi-Fi snapshot, and the scoped trust commands confirmed a test CA was absent, installed, then absent after removal.

The live managed proxy check used the installed helper on the Mac Wi-Fi service. A disposable HTTPS fixture supplied one intercepted response, one unread tunnel and one rejected CA during recording. Replay refused the unapproved destination and matched the approved response with its server stopped, zero mismatches and zero upstream connections. Normal exits restored the original Wi-Fi snapshot and removed the session CAs. After a forced stop, a fresh `wf mimic proxy restore` restored the same settings and removed the replay CA from the simulator. The cassette passed file verification and the sanitized report is `run-18c6f599a2e25294`.

### Observe an Orca simulator pairing

Use Orca Mobile 0.0.68 on the disposable simulator and approve its deep-link scheme with `wf test prepare-ios --fresh mimic-proxy --apps-from rca --app com.stably.orca.mobile --scheme orca=com.stably.orca.mobile`. Start a fixture RCA service and executor, then start `orca-serve` with `--mobile-web-dir` pointing at the full mobile web bundle from the installed Orca desktop app. On the Mac trial, Orca Desktop 1.4.255 provided that bundle at `/Applications/Orca.app/Contents/Resources/app.asar.unpacked/out/mobile-web`. A manifest alone let the phone pair but left the app on “The latest app could not be downloaded from this host.”

Mint a fresh pairing offer at the fixture's address, or give the pairing command the address of a loopback `wf mimic proxy --upstream` observer in front of that fixture. Open the link with the Appium driver, tap **Pair**, complete the first-run preferences, then open the fixture desktop and check its workspace list. Keep the pairing link out of the saved evidence.

The loopback observer saw two HTTP 101 upgrades and 784 WebSocket text frames, 392 in each direction. Appium opened the fixture desktop and saw its workspace picker. The observer found zero named RPC methods in the captured frames. Orca's paired WebSocket carries encrypted application messages. The managed explicit-proxy run collects intercepted, tunnelled, and refused connection counts separately from this direct loopback trace.

The transparent simulator run rebuilt the pinned Orca Mobile 0.0.68 source with Xcode's simulator signing. The unsigned build authenticated to the fixture and failed when SecureStore tried to save pairing. The Xcode-signed build passed the pairing confirmation, onboarding and the Create worktree picker with `fixture-repo` selected. The local reports and recordings are `run-85c552ddcf5fd135`, `run-543b7f891caa2c9d` and `run-a9ca97bd34ccc804`.

The signed run used the fixture's original loopback endpoint. The PF lease redirected two WebSocket upgrades and a separate HTTP health probe to Mimic. The record proxy bound its upstream connection to the lease's loopback alias. The validated cassette contains 435 encrypted frames in each direction and zero visible RPC method names. We closed the lease, stopped the fixture and read the same health response from offline replay with zero mismatches or upstream connections. The encrypted socket entries remained unused. The offline result is `run-4d7106a3846e9865`. The app, proxy and Appium listeners closed and the fixture state directory was removed.

### Drive an owner's iPhone

For live setup and troubleshooting, issue `wf ios` commands directly and choose each action from the current accessibility tree. Keep the Appium server and session running across commands on the selected app. Preserve the app and its state when changing focus. Avoid relaunch or session teardown between observations and actions. Use this approach for pairing, certificate installation and trust, Wi-Fi proxy setup, and restoration.

Use the fuzzer once an isolated fixture and its completion criteria are ready. It drives the same harness to discover or replay repeatable feature journeys. For a Conductor chat test, it can open the fixture chat, send one prompt, and verify the reply and reopened history.

### Prepare Appium for a physical iPhone

1. Connect the iPhone to the Mac over USB and confirm it appears in Xcode's **Devices and Simulators** window. The owner approves the trust prompt and enables Developer Mode if required. Record the hardware UDID from Xcode for the test session. [Appium device preparation](https://appium.github.io/appium-xcuitest-driver/latest/getting-started/device-setup/)
2. In Xcode, select a development team you can use for this phone. Provision the Appium driver's `WebDriverAgentRunner` target with an Apple Development certificate and a bundle ID available to that team. Build for testing against this device. A revoked certificate or missing provisioning profile must be resolved before starting the Appium session. [Appium real-device provisioning](https://appium.github.io/appium-xcuitest-driver/latest/getting-started/provisioning-profile/)
3. Pass that team and bundle ID as default capabilities on a loopback Appium server with the XCUITest driver installed. Set `apple_team`, `wda_bundle` and `iphone_udid` locally. The app under test is the copy of Conductor already installed from the App Store.

```sh
caps=$(jq -cn --arg team "$apple_team" --arg bundle "$wda_bundle" '{
  "appium:xcodeOrgId": $team,
  "appium:xcodeSigningId": "Apple Development",
  "appium:updatedWDABundleId": $bundle,
  "appium:wdaLocalPort": 8137
}')
appium --address 127.0.0.1 --port 4737 --default-capabilities "$caps"
```

In a second terminal, select the real phone by UDID and inspect the app's elements through the harness.

```sh
export WF_IOS_DRIVER=appium WF_IOS_APPIUM_URL=http://127.0.0.1:4737
export WF_IOS_APP_ID=build.conductor.mobile.prod
wf ios hierarchy --device "$iphone_udid"
```

Confirm the hierarchy contains visible controls from Conductor before scheduling the capture. A successful Appium status request only checks the server. A completed hierarchy call checks the signed runner on the selected device. Close the Appium session with `wf test prepare-ios --stop-automation "$iphone_udid"`, then stop the Appium server. [Appium signing capabilities](https://appium.github.io/appium-xcuitest-driver/latest/reference/capabilities/#webdriveragent)

### Expose an explicit listener to one test iPhone

Use a specific private or link-local IPv4 address on the Mac and the current iPhone IPv4 address on that network. Keep the session brief and name only the fixture destinations you intend to capture. The listener drops connections from other source addresses. It also refuses destinations outside the allowlist in both record and replay.

```sh
wf mimic proxy record --set "$fixture_set" --allow-host "$fixture_hosts" \
  --listen "$mac_ip:18700" --client-ip "$iphone_ip" --duration 300 \
  --ca-out "$scratch/phone.pem" --ready "$scratch/phone.json"
```

Save the current iPhone Wi-Fi proxy settings. Open the advertised enrollment URL directly in Safari and follow the CA installation and trust steps above. In the active Wi-Fi network's settings, set **Configure Proxy** to **Manual** with the advertised address and port. Restore the original Wi-Fi proxy settings and remove the CA profile after the trial. Confirm the listener has stopped and the phone no longer trusts the session CA. This setup uses manual device settings. The simulator journal and `wf mimic proxy restore` operate on the simulator and its Mac service.

For repeated captures on the same iPhone, add `--ca-name iphone` to the phone-scoped record and replay commands. Mimic creates the named CA on first use and keeps its key in owner-only state under `${XDG_STATE_HOME:-$HOME/.local/state}/wf/mimic-cas` on the Mac. Install the public certificate on the iPhone once. The same CA works across process and device restarts as long as that state is retained. Restore the Wi-Fi proxy after each capture. Remove the trusted profile when retiring the named CA. Choose a new name to rotate it.

For Conductor's local-workspace remote control, keep the Mac open and pair the same account with the disposable fixture. Conductor documents end-to-end encryption between the phone and the Mac through its relay. Treat observed relay envelopes as transport evidence. Compare workspace and chat behavior against the authorized desktop fixture trace for operations inside the encrypted payload. [Conductor Remote Control](https://www.conductor.build/docs/reference/remote-control)

## What this covers

- Client: T3 Code 2.3.0 (iOS simulator). Journey: launch already paired, reconnect, open one chat.
- Protocols on the device: HTTP/1.1 and WebSocket to a server address the app is configured with.
- The explicit HTTPS proxy: record and offline replay of HTTPS and TLS WebSocket fixtures using the downloaded CA, including trust removal and coverage gaps. Loopback flow tests verified CA download and destination restrictions for the peer-restricted listener. The physical device still needs signed WebDriverAgent and a capture run.
- `wf mimic proxy check`: the recorded set against a replay of itself and against a disposable RCA stack, with a changed-reply negative control.
