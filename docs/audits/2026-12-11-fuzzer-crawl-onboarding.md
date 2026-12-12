# Mobile coding-agent onboarding crawl

Tracked in [#130](https://github.com/nuesslerm/mobile-learning-app/issues/130).

## Fixture and coverage

The browser harness drove the Expo web export of our Coding Agent screen in a disposable mobile viewport. Every branch began from a loopback reset endpoint that cleared origin storage, then reopened Coding Agent. The fixture mocked desktop discovery, token exchange, the authenticated session check, the desktop summary, and an empty workspace catalog. Pairing code entry and the rest of the interaction used the app's rendered controls. The fixture covers the unpaired state, paste entry, a malformed code, a paired desktop, and an empty workspace list.

| State | Verified actions or outcome |
| --- | --- |
| Connect your desktop | Pair desktop opened the scanner instructions. |
| Pairing | Paste code instead opened the code sheet. |
| Paste sheet | Submitting a valid fixture link reached the paired desktop. Submitting a malformed code reached the inline error. The underlying Paste code instead control was visible to the hierarchy and blocked by the sheet. |
| Invalid code | Try Again returned to pairing. Paste code instead opened the input directly. |
| Paired desktop | Open Fixture desktop requested the workspace catalog and opened the list. |
| Empty workspace list | The app displayed “No workspaces.” The workspace search and options were visible. |

The pilot visited six states. Seven transitions completed, one attempted control was blocked, and no declared actions remained pending. The successful path needed four graph actions. Its synthetic code entry action included focus, typing, and Save. The camera scanner, OS permission prompts, and feature-flag variants are outside this web fixture's action set.

The companion populated fixture used the same pairing flow with one mocked workspace. The crawler reached “Sandbox workspace” and verified its own four-action replay. Its destination fingerprint differed from the empty fixture's. Separately, the app's flow tests exercised a denied camera permission on refocus and an invalid code followed by a successful mock exchange. Both passed with the Tamagui and Orca skin configurations. OS camera dialogs are outside the browser fixture.

A separate browser fixture replayed a two-action path to its deepest checkpoint. Changing one branch in the next build invalidated its incoming edge and dependent route. The sibling branch reverified, and the original graph stayed available.

## Mobbin comparison

| User goal | Our observed path | Comparable iOS flow | Review finding |
| --- | --- | --- | --- |
| Recover from a rejected credential | The malformed paste closes the code sheet. The primary Try Again action returns to scanning. The adjacent Paste code instead action returns directly to entry. | Claude's verification step provides Change email address within the active sign-in journey. [Claude onboarding](https://mobbin.com/flows/b2b69e75-9b22-4e3e-8373-0efbffe8fedf?tab=screens) | When the failed method was paste, make the primary retry return to paste entry. This would remove the extra action in the graph's Try Again path while preserving the scanner option. |
| Start useful work after setup | Pairing lands on a desktop card. Open Fixture desktop reveals “No workspaces.” The observed empty screen offers search and options. | GitHub's Agent sessions screen exposes New Session and then shows a queued receipt after the prompt is submitted. The capture starts with an existing account and repository. [GitHub agent session](https://mobbin.com/flows/b94dd09a-25d1-486a-9611-aaa52e52db37?tab=screens) | Give the empty workspace screen a primary next step that fits the attached desktop, such as explaining how to add or open a workspace there. Keep the desktop identity visible. |
| Interact with a modal | With the code sheet open, the hierarchy still exposed Paste code instead. The harness rejected the tap because the sheet intercepted it. | The local graph and rejected tap establish this finding. | Verify keyboard and accessibility focus in the paste sheet. If the underlying control is reachable by assistive technology, hide it until dismissal. |

## Reproduce

Build the web export with `wf test prepare --web`, then run from the repository root.

```sh
PYTHONPATH=clis python3 -m fuzzer.tests.fixtures.onboarding \
  --wf "$(command -v wf)" --export frontend/mla-tamagui/dist \
  --store /tmp/coding-agent-crawl --build "$(git rev-parse --short HEAD)" \
  --verify-terminal
```

Add `--populated` to run the one-workspace fixture with a separate graph. The graph records action definitions, destination fingerprints, shortest verified replay routes, and screenshot paths. Use a fresh store for a fresh baseline. To resume an existing pilot graph, use the same build and supply the original loopback port with `--port`; it is shown in the generated fixture catalog.

## Onboarding UX follow-up

After a malformed paste, **Try Again** opens the code field directly. The previous path returned to pairing and required another **Paste code instead** tap. **Scan QR code** remains available from the error screen. While the code sheet is open, its background controls are hidden from accessibility and cannot receive input. The empty workspace list explains how to open a project on the desktop and offers **Refresh workspaces**.

The updated browser fixture visited six states, attempted eight actions, and finished with zero blocked or pending actions. It verified that the error's primary action reaches the code field and replayed the four-action path to the empty workspace list. The local recording and screenshots are in verification bundle `run-91344e15f305e97e`. All 38 T3 Mobile flow tests passed in each skin. The refresh test verified that a workspace added at the mock backend appeared after one tap.

## App-wide browser crawl

The onboarding fixture above covers the pairing journey. The broader browser sweep starts independently in Library, Tamil, Settings, Coding Agent and Dashboards. Browser discovery matches accessibility controls to unique, visible DOM selectors, then adds a separate action for each screen fingerprint on which a control is reachable. Each fingerprint preserves its route, normalized DOM and accessibility hierarchy, and offered actions. The crawl takes a screenshot of the root and every reached destination. Replay restores the shortest path and checks each fingerprint before proceeding.

Build a local web export, then run each seed in its own fixture store. The port baked into the export should match the fixture server port when the journey exercises a backend.

```sh
EXPO_PUBLIC_AGENT_BASE_URL=http://127.0.0.1:18131 \
EXPO_PUBLIC_LEETCODE_BACKEND_BASE_URL=http://127.0.0.1:18131 \
  wf test prepare --web

PYTHONPATH=clis python3 -m fuzzer.tests.fixtures.mobile_app \
  --wf "$(command -v wf)" --export frontend/mla-tamagui/dist \
  --seed library --store /tmp/mobile-crawl-library --port 18131 \
  --build "$(git rev-parse --short HEAD)" --max-actions 80
```

Use the same build, store, seed, color scheme and port to continue the pending frontier. The fixture resets browser storage before each restored path. The graph records outgoing actions, blocked attempts, observation hashes and screenshot paths. The recording includes both the crawl and a replay to a deepest reached checkpoint.

The browser sweep uses local fixture data. Physical camera capture, seeded signed-in accounts and workers, rich editor gestures and synthetic text beyond declared fixture inputs need their own fixtures or actions. A stopped branch, page with no new actions, or positive budget remainder does not establish app-wide exhaustion.

Use the editor and handwriting seeds to start inside those deeper parts of the app. The editor fixture settles the initial keyboard state through the visible Done control. A reset that gives a different root fingerprint stops further root actions, preserves both observations and screenshots, and leaves the untried controls pending. The initial editor probe exposed this mismatch when the keyboard state differed between cold launch and reset.

### Depth-first walkthrough

Pass `--traversal dfs` to the browser fixture command or to `wf fuzzer crawl` to follow the current branch before exploring its siblings. A branch continues in the same live session while its next verified checkpoint is available. When it backtracks, the crawler resets the fixture and restores the verified path to the next action. Both traversal modes use the same graph for a given fixture and build. The browser fixture records the longest acyclic route it observed and attempts that exact route again during verification. The CLI's `--replay-to` still checks the shortest verified route to a fingerprint.

### Browser gesture walkthrough

The browser catalog can declare a swipe from an exact, currently visible element to a viewport-relative destination. DFS saves the recipe on the edge and resolves the element’s position again for replay. The mobile browser fixture gives new DFS graphs Pip’s three dock targets, the agent-layer and options-sheet dismiss swipes, and both horizontal and vertical scrolls. Select `--seed gestures --traversal dfs` for the focused fixture. Existing graphs keep their original action policy. Use a fresh store to add gestures to a crawl that started with the older catalog.

The local fuzzer fixture permits the CanvasKit CDN so the mascot also appears in recording frames. The 13-second phone-framed tour verified Pip moving from right to left to bottom and back, the Coding Agent options sheet closing with a swipe, and horizontal and vertical scrolls. Local recording bundle `run-ee2a1211f2243015` passed readback.
