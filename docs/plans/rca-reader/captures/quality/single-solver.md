# Reader single-solver comparison and installed check

January 1, 2027 · [Issue 143](https://github.com/nuesslerm/mobile-learning-app/issues/143) · [Earlier release evidence](../journeys/review/release.md)

Claude Sonnet 5.5 high was the only setting with five compact, complete, directly usable solutions inside 30 seconds. Claude low and medium both finished in a median 9.9 seconds but missed the size limits on five and three tasks respectively. Kimi low delivered all five on time and three within the size limits. This makes Claude high the first candidate for a larger Reader trial. No provider or timeout default changed.

## Observed results

Each configuration had five tasks. Times are seconds. The 30 and 45 columns count answers with all eight sections and all code checks passing unchanged. Compact counts those successes by 45 seconds with two question bullets of at most 32 characters each and a first answer line of at most 12 whitespace-separated words. It measures length only. T means the 45-second deadline expired. ✗ marks a finished answer missing the required class.

| Model | Effort | By 30 s | By 45 s | Compact | Finished median | Range | Flight | Oranges | Coins | Dice | Water |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| claude-sonnet-5-5 | low | 5 | 5 | 0 | 9.9 | 8.7–12.0 | 12.0 | 9.9 | 11.2 | 8.7 | 9.4 |
| claude-sonnet-5-5 | medium | 5 | 5 | 2 | 9.9 | 8.6–20.8 | 20.8 | 9.9 | 11.1 | 8.6 | 8.7 |
| claude-sonnet-5-5 | high | 5 | 5 | 5 | 21.8 | 8.8–26.6 | 26.6 | 20.2 | 25.2 | 8.8 | 21.8 |
| deepseek-v4.1-flash | low | 1 | 2 | 2 | 33.8 | 25.6–42.0 | T | T | 25.6 | 42.0 | T |
| deepseek-v4.1-flash | high | 0 | 1 | 1 | 40.6 | 40.6–40.6 | T | 40.6 | T | T | T |
| gpt-6.3-astra | low | 4 | 5 | 5 | 23.5 | 19.2–31.4 | 31.4 | 23.5 | 24.1 | 21.0 | 19.2 |
| gpt-6.3-astra | high | 4 | 5 | 5 | 23.8 | 19.3–35.4 | 35.4 | 23.8 | 19.8 | 19.3 | 28.0 |
| kimi-k3.2-flash | low | 5 | 5 | 3 | 12.0 | 8.9–19.9 | 19.9 | 9.1 | 15.0 | 8.9 | 12.0 |
| kimi-k3.2-flash | high | 4 | 5 | 5 | 23.3 | 16.7–30.6 | 30.6 | 20.7 | 23.3 | 23.4 | 16.7 |
| minimax-m3.1-flash | low | 3 | 3 | 0 | 17.0 | 8.6–21.6 | 8.6 | 17.0 ✗ | 11.5 ✗ | 17.0 | 21.6 |
| minimax-m3.1-flash | high | 3 | 4 | 4 | 26.8 | 16.1–33.6 | 27.5 | 16.1 | 26.2 | 33.6 | 41.1 ✗ |

Of 55 requests, 39 passed directly by 30 seconds and 45 by 45 seconds. All seven timeouts were DeepSeek. MiniMax omitted the Solution class on Oranges and Coins at low effort and Water at high effort. Calling those functions separately confirmed the algorithms. Across the 48 completed responses, all 221 individual examples passed when allowing standalone functions.

Correct examples do not guarantee good explanations. The Oranges diagram requires a 0 for each starting source and + for reachable cells. Claude low used 2 for the source and medium used the original numeric grid for the oranges. High used the requested notation. Codex wrapped its grid in backticks. These are source observations, not a rendering test.

## What ran

This is a local solver comparison on January 1, 2027, Berlin time. Each configuration received the same five first captures. Each call started a new conversation and had a single 45 s deadline from CLI launch, with a 30 s target. No backup model, extra solver, answer reuse, repair, tools requested in the prompt or manual retries. The normal Reader configuration stayed unchanged.

- The ChatGPT subscription ran GPT-6.3 Astra through Codex 0.177.4. The Claude Team subscription ran Sonnet 5.5 through Claude Code 2.1.353. Both used RCA’s [Sessions](../../../../../backend/remote-chat-agent/cli-driver/src/infrastructure/sessions.rs) with a local launcher, the owner’s signed-in CLI homes, an empty working directory and no injected API key. Codex used app-server, Claude used stream-json. Each turn set reasoning effort explicitly. Claude medium was added after the low and high results.
- OpenCode 2.5.1 ran the three Go models directly with one pinned model and variant per invocation. The RCA chat adapter did not pass a variant through to OpenCode. The session exports identified the requested models and variants. Runs on the same subscription were sequential. The three subscriptions could run concurrently.
- The [Reader prompt](../../../../../backend/remote-chat-agent/service-core/src/domain/problem.rs) and text evidence were fixed across candidates within a task. Flight Discount and Rotting Oranges used saved primary AX prompts. Coin Change, Dice Combinations and Trapping Rain Water used that same instruction prefix through the line before Evidence, then their first captured accessibility blocks in order, each nonempty trimmed text prefixed by its role in brackets. Local capture tags were l-chrome-coins-ax-1, l-chrome-dice-ax-1 and h-chrome-water-ax-1. Compare SHA-256 values before rerunning. The different CLIs still supply their own system instructions.
- Each Python fence ran in a separate restricted interpreter with file and network checks, a CPU limit and a wall timeout. Use the four Flight and five Oranges checks from [the pilot](../pilot.json) and the four Coins, five Dice and five Water vectors in [the expansion](../expanded/cases.json). Flight and Dice receive stdin. Call orangesRotting, coinChange and trap on Solution for the other three. Separately test a standalone public function if the class is absent.
- The [measurement rows](single-solver.json) include input and output hashes and the CLI observer’s times in milliseconds. First is first nonblank answer text, code is the first closed Python fence and end is the terminal event or observed cutoff. OpenCode JSON can deliver a whole text block at once. These times do not measure first provider token or Reader paint. Neither subscription pricing nor hidden provider retries were measured.

## Limits

One attempt per task per setting, five different tasks per setting. The Mac exceeded the benchmarking skill’s load threshold throughout. Treat the observed deadlines as outcomes of this busy-machine trial. The latency samples cannot establish a controlled speed ranking. The table excludes timeouts and incorrect submissions from medians. A short median can coexist with poor coverage. The inputs were text only, with no new screen capture, image interpretation, routing, follow-up, hosted deployment or UI rendering. Passing these vectors does not establish correctness on hidden cases or validate the explanation.

## Installed shortcut check

At 15:26 Berlin, the signed release in Applications matched the local build byte for byte. The tested [dev revision](https://github.com/nuesslerm/mobile-learning-app/commit/3a6539c15) retained the [hybrid default](https://github.com/nuesslerm/mobile-learning-app/commit/16be03b82). The existing paired installation had hybrid selected. See the [controlled window recording](installed-143.mp4). Chrome 159.0.8154.113 ran on the built-in screen at 1512 × 950 points, scale 2. The recording covers just that window. The separate [Reader journeys](../journeys/review/release.md) cover rendering.

1. In a controlled practice page, ask for a Python positive_sum function that ignores nonpositive values. Press Control Option Command N. Confirm the new selection via problem.get.
2. In that window add “Only count distinct positive integers” and the example [3, 3, 5, -2] → 8. Press Control Option Command S. Confirm two ordered sources on the same problem, question and thread.
3. Read each image back with problem.source and compare against the matching accessibility text. Both images showed the correct page state. Only the second had the distinctness requirement. Both answers completed and passed empty, nonpositive, mixed and duplicate tests. The duplicate input changed from 11 to 8.

| Press | Hosted receipt | Source PNG SHA-256 |
|---|---|---|
| New | 436327FA-7388-42D6-83C6-18F2C682E77D | 48df344e6632f530330fce8b6193c30c9d82c7d275b799e4a9a7822ba9fbd292 |
| Follow-up | 2C01E06C-7C8A-4EA7-9EE8-819DFA1DB442 | 48c126f4fc5140f768e8ed5478bcea7b9d9672e214090651c8dc856bda4f0b7b |

Earlier test-control failures are excluded. The initial key sender exited without a confirmed press. A signed diagnostic build verified four registered shortcuts and both permissions. The test switched from a synthetic Space event to a page transition triggered by the first receipt. A first-only run exposed a stale sequence check. The final sender waits for a new sequence at or after each individual key event. The release was restored before collecting this pair.
