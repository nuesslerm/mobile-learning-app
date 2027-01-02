# Reader comparison results

[Private history](https://ch-hg4fr66cj4.taila61461.ts.net:8898/trends.html#history) · [Results and checkpoints](campaign.json) · [Recorded export](teaching.cast) · [Correction controls](correction.cast)

Keep the original prompt. Across four new tuning families it passed all four code checks and three explanation reviews. Asking for an explicit input, justification and single example together passed three code checks and zero explanation reviews. One matched observation per setting cannot isolate which instruction caused the regression.

## Initial comparison

Four fresh families included one design follow-up using each pipeline's own original answer. Times are medians to parsed code and completion on the local Mac. Recorded Reader clips begin after generation. The private dashboard keeps the two clocks separate.

|Assignment|Correct and valid|Generated|Valid structure|Beginner|Agreement|Code|Complete|Reported tokens|
|---|---:|---:|---:|---:|---:|---:|---:|---:|
|A · Sonnet medium|4/5|5/5|5/5|3/5|3/5|5.42 s|7.99 s|52,791|
|B · Sol low|5/5|5/5|5/5|3/5|5/5|9.75 s|13.56 s|135,829|
|C · Sol code and Sonnet explanation in parallel|3/5|5/5|3/5|0/5|2/5|8.75 s|15.18 s|186,963|

These are original verdicts. A CSV answer displayed pseudocode instead of its checked Python. Sol's first design review demanded executable behavior from a sketch. Neither is dependable promotion evidence.

## What failed

- Wheel · [A](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=736b1f581f62e40e9352cef2c538302e9c0c67f46a262831f11a7c7d10d38d5f) · [B](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=fd138772f3be1bec9740e7e234a1cbb462e926d8d1756597ebcbae0e6dd1d15b) · [C](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=7fbad8da640c956735a5ba4b34f80271a2ec3ffe861633aabdcfda5978519f08) · [B2](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=e2f1c3513348a891242f5c352ef3eaeb3048045f4d3a397c342242f018e7b492) · [C2](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=62b64062a2ad8ab80d54dbf0a4114cd86c33e71710a5f0d3d153c3835f53fe90). Missing limit or unexplained count. Both programs returned three rides.
- Aliases · [A](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=3d0d17bc3ec3de354884a18018aa64c29c3102dd4daa367ee2dd305082b793da) · [B](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=21e2cae11cc5153a867e03771f3c4055168a27f9ca6278e1210b9e48a0877c89) · [C](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=64f69109102097657bb8015432a9ff33f32ccfc9a9ec994f03bbca8312441680). The split diagram merged separate edges into misleading boxes.
- Quote · [A](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=fd6addbcb51bdd657b51d8047ad070150ea212f0a836b836e17a7fd9bf0c6d43) · [B](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=da3707c9dbe4c312ef7ca86728fb97d9f35324985560735be9f0789d593cc9c7) · [C](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=d47da8c22e8176574f51b5439b2d549bf9fe81c1a9942d1c4e03a4120a3ce23d) · [D](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=9d0eeb419db4389197e38fce05e417a15f566f81132ac7f3ef10d4b73c8a76fa). An extra program contradicted the quoting rule. The sequential answer overstated test coverage.
- Loans · [A](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=43aac252d7d535d89f5bf326ec10ff688e8ce9287370589ebe82522b4b290095) · [B](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=e06743f153c8aade511627ed781224f6ccf25cc8427002673d6c04e9418c2414) · [C](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=afa3046746aea3af1ec37bcfc2ee94af091b16fdeab7eace5d40d607027d6874) · [A follow-up](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=03fa9e7b85555674d2a843b8444773bee29bcbf6ffca8d2a82c1f8a8e91f3e7c) · [B follow-up](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=85f6bc9b6eec8cfdb6b4c13bc504440a7d46933ce1a39fa3a8bcc8e8839b67db) · [C follow-up](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=940e1d29fc6794c38c54d001fc0baa80daa93369614414b71c31e1519914c066). Duplicate loans went unchecked or the prose named different fields. Check both presses.
- Factory · [A](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=a6485b2cdcc056fb05f8a346cd6a02b3a7d0dc5821ea02a2ebed0e810612f660) · [A3](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=731809d25b15bd1e89f135ab4d698b4f041f0fde80db8963ec3bafd42695e0e7). The revised answer divided by speed instead of seconds per product.
- Spiral · [A](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=8baa9a6872c0da61ed902baaf53e45d2729eff8aa463850c37ee6c78bd1c8771) · [A3](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=5e0d4ecfefc3abdf6beca085080358ab3ebf54f20573befaf5ef0bc6be87abc3). One trace omitted the edges. The other claimed to skip an edge it read.
- Weekday · [B](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=ebe12baff9804734803b682dc89000d81d1554d239d15f56216dbfc96001c195) · [B3](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=301ff82f2df434ec4bd28c487571c7fcdc2349bdbd119f6f41ee0f27846ff9f7). The revised trace stopped a weekend too soon.
- Revisions · [B](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=661334b04d5337ab109d6680b92271af441bf8025ffd45ed2efa34f09acd882b) · [B3](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=19542a7b296dd2a15257c419a6785bd8cc3b851dc52dec013f3f88c3a83e1046). Prose occupied the diagram section and blocked automatic relationship extraction.

The two wheel interventions used a new teaching suffix. Sol supplied the missing limit. The split explanation added the sums but left an unexplained formula. These two manual rechecks have no new independent score. The partial reuse has no fresh timing. Replaying only the code fence label restored Python in the CSV pane. Removing a redundant list of comma-separated edges restored a single path in the alias example. None of these display controls replaces the original.

In the calendar test the original mutant activated at ten days. Six working days starting on Friday already span two weekends. The corrected mutant skips just the first weekend and returns Saturday instead of Monday. Both saved suites passed the reference and rejected all six defects. Retain the old score files privately. The calendar treatment's one-day illustration is accurate but incomplete, so exclude the disputed agreement judgment.

## Validation

One fresh Sol consistency call graded six answers in 11.86 seconds and used 27,684 tokens. The alias control agreed. The CSV original, factory treatment, sequential CSV, split loan and spiral treatment contained conflicts. Checking every answer caught four of five, missing the reciprocal unit. Using missing sections, duplicate example programs and repeated Python fences as triggers would review three of six, catch two conflicts and miss three. One trigger came from the alias source. Neither policy proposed an edit to the clean control. This is a paired replay of the admission rules on one batch. Per-request judge latency and token savings remain unknown.

Providing the actual code to Sonnet after Sol cost one new call and 10,394 tokens. It removed the erroneous comment about quotes but claimed coverage of spaces-only inputs. A faulty encoder that changes only spaces passed the suite. This was zero complete repairs in one attempt. Reused solution time is excluded. No new review stage qualifies.

In a mounted Reader flow the initial answer was visible after 20 ms, the diagram change after 46 ms and the code change after 61 ms. These are elapsed times in a saved control after delivery, measured in the test DOM. Both corrections kept the other pane and the 210-pixel offset. Service tests cover previous revisions, unchanged code and late corrections. A saved design repair added just the missing relationships and cleared the retry state without improving the visible explanation. Keep it ungraded.

The ledger charged 20 architecture, 12 tuning and 9 blind review invocations. The 1,000,363 reported tokens include the reviewers. Codex reported remaining allowance above the 40% reserve. Claude did not report utilization, so the count ceiling applied and headroom is unverified. Keep all 19 verification slots separate. No historical case counts here.
