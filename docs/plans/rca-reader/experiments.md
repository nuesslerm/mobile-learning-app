# RCA Reader pipeline experiments

The Reader team needs to compare small changes to prompts, models and pipeline stages without spending an entire subscription window or losing slow answers. This plan builds on the [first single-solver comparison](captures/quality/single-solver.md) and the [shared contracts decision](../../adr/0012-share-observability-and-evaluation-contracts.md).

## Running a comparison

Focus this work on the RCA Reader. Keep contracts reusable, but defer a general evaluator catalogue, plugin framework and second application. The Reader defines its input variants, stage behavior, output schemas and scoring rules.

One `wf` command should validate and execute a declarative experiment. Each model entry owns its reasoning levels, named input variants, repetitions and timing targets. For example, Reader can map a variant named `combined` to the accessibility text and screenshot from one capture. Validate availability and supported modes against the subscription before running. A failed trial stays with its requested model. No fallback solver participates.

Describe the pipeline as a directed graph. A stage names its dependencies, model, parameters, prompt revision, inputs and evaluators. Independent stages can run in parallel. Conditional stages can run when an earlier result warrants them. Record which path actually ran.

Run locally through the actual RCA service and execution infrastructure. Use the same prompt construction, provider adapters, streaming and parsing for isolated stages with recorded inputs and for end-to-end trials with the application. Each stage can have its own model and reasoning effort. Stream available results immediately. Allow independent subscriptions to run concurrently, measure queue time separately and resume interrupted experiments without repeating completed trials.

## Timing and comparison

Let benchmark generation finish without a fixed elapsed-time cutoff. Record the observed time to usable output and full completion. Score at 10, 20, 30, 45, 60 and 90 seconds and at completion. A correct answer finishing at 90 seconds misses the 30 and 45 second completion targets and still receives a correctness score. Retain the state available at each target so a later correction cannot count as an earlier success. Flag suspected stalls separately. Keep provider interruptions distinct from completed results.

The [previous comparison](captures/quality/single-solver.md) stopped the CLI at 45 seconds. The Reader also enforces a 30-second deadline inside the service. An uncapped experiment needs to account for every enforcing layer. Leave the normal application policy unchanged. Compare matched cases and conditions at common thresholds. Keep unmatched observations visible separately.

## Reader pilot

Start with Claude Sonnet 5.5 through Claude Code and GPT-6.2 Sol and GPT-6.3 Astra through Codex. Verify low, medium and high effort for each, beginning with hybrid inputs. Use the existing 13 algorithm problems and five design-note cases first. Expand with fresh Python implementation, debugging and test-writing cases. After optimization, establish a permanent regression dataset including held-out cases.

Use smoke checks to verify the setup only. Cover different problem families and repeat independent trials before ranking finalists. Count a follow-up as another step of its case, never as an independent repetition. Routine runs stop after exploration. Report inconclusive results when the budget cannot distinguish candidates.

Compare a combined call, sequential generation, parallel generation, parallel generation with validation and parallel generation from a shared plan.

## Sampling and usage

| Default | New model calls | Purpose |
|---|---:|---|
| Startup smoke check | 0 | Exercise recorded fixtures locally, including parsing and scoring |
| Initial exploration | At most 60 | Screen candidates and investigate the most promising results |
| Routine optimization | At most 12 | Evaluate one targeted change, aiming for five minutes |

These are configurable ceilings. The five-minute target does not interrupt a generation. Stop admitting work when a budget is exhausted and let in-flight calls finish. Reserve capacity before dispatch so parallel workers cannot spend the same remaining call. Resuming an experiment preserves its usage.

For example, screen nine model and effort settings on four matched initial captures with one solver call each (36 calls). Allocate up to 20 further calls to the two most promising candidates for revisions, additional cases and independent repetitions. Leave up to four calls for judging. If routing or other stages require fresh calls, reduce the work that fits in the same 60-call budget. Report incomplete coverage.

Screen all candidates on the same initial cases. Spend additional calls on promising configurations, prioritizing matched follow-ups and unresolved differences. Do not automatically run a full comparison or final verification matrix. For routine prompt edits, rerun only the affected stages and the strongest relevant alternatives.

Before execution show estimated wall time, fresh invocations by subscription, projected usage and eligible saved results. Count routing, generation, optimization, validation and judging against the same budget. Reserve 40% of each subscription's applicable usage windows, configurable per subscription. Sol and Astra share the Codex allowance. Check usage before and during a run. Defer work that would breach the reserve. When reliable telemetry is unavailable, enforce an explicit invocation budget instead and report the uncertainty. Never request approval to exceed a limit.

Cache stages independently. Reuse a stage only for an exact match of its effective configuration, input history, upstream outputs and repetition. Invalidate affected downstream results when inputs change. Label reused observations, never count one twice and never report cached execution as fresh latency.

From the [recorded first-answer runs](captures/quality/single-solver.json), Sonnet averaged 14.18 seconds across 15 calls and Astra 24.54 seconds across 10. Matching local CLI usage records by prompt hash gave approximately 18,775 and 26,939 total tokens per call respectively, including cached input. The first run used text only on a busy Mac. Use Astra as a provisional estimate for Sol and recalibrate from the first live trials with hybrid inputs, follow-ups and subscription usage. Token totals do not determine subscription charges.

Optimize model and effort first, then prompt wording, context and input representation, generation architecture, validation and correction. Hold other variables fixed within each comparison. Test interactions among the strongest candidates last.

## Judging results

Rank correctness, reliability, explanation quality and usability, time to usable answer, total completion time, then cost, in that order. Apply executable checks, schema validation and reference checks wherever possible. For remaining judgments, prefer inexpensive qualified OpenCode Go models. Reserve stronger independent judges for ambiguous results and explanation quality. Assess beginner comprehension, diagrams and glanceability from rendered frames with a vision model. A candidate cannot be its own sole judge. Mark unjudged dimensions as unknown.

Score initial answers and revisions separately. Check whether a revision was necessary, whether it applied new requirements, preserved earlier constraints and avoided regressions.

Optimization objectives are at least 95% correctness on each step, 99% successful generation, 99% structurally valid answers and 90% beginner-understandable explanations. Aim for median usable code within 10 seconds, median completion within 20 seconds and p95 completion within 45 seconds. Report denominators, distinct cases and uncertainty. Repeated observations of one case do not establish coverage of other problems.

Measure latency and reliability with OpenTelemetry and use provider usage records for consumption and cost. Extend the existing dashboard with model rankings, prompt revision comparisons, regressions and latency distributions. Link aggregates to individual invocations, their inputs and synchronized Reader recordings where available.

Keep structured results in local SQLite and request bodies, outputs, images and recordings in local files. Reuse the [private replay mechanism](captures/journeys/replay/README.md), redact credentials and exclude raw captures from public reports.

## Optimization and promotion

The optimizer can use successful and failed cases, outputs, scores and traces to identify recurring failures. Record a hypothesis for each proposed revision and benchmark it against the current baseline. When justified by the evidence, vary model and effort, prompts, context selection or compression, input representation, output schema, stage dependencies, validation or available tools. Preserve the exact differences for reproduction.

Run without manual approvals. Stop scheduling work when the budget is spent, the applicable objectives are met or successive revisions fail to improve results meaningfully. Record the stopping reason. Define the applicable checks, meaningful improvement and comparison window before evaluating candidates.

Promote a configuration automatically only when matched evidence demonstrates an improvement and the candidate passes all applicable correctness and regression checks. Preserve the previous configuration for rollback. Keep the current configuration when evidence is missing or inconclusive. An exploratory ranking alone cannot justify a production change.

## Acceptance examples

- With one call left and two stages ready, only one starts. Restarting the run cannot grant another call.
- With the Codex reserve reached, defer both Sol and Astra. Eligible independent work on Claude can continue within the remaining budget.
- After editing only the explanation prompt, reuse the unchanged solution. Recompute the explanation and its dependent checks.
- If a faster answer loses a previously satisfied constraint on follow-up, retain the previous configuration and show the failing case in the report.
- If a required judge cannot run within the budget, keep the current configuration and record the missing evidence.

## Delivery order

1. Define shared observability contracts and implement the Rust bindings.
2. Migrate RCA instrumentation for Claude, Codex and OpenCode.
3. Build the prompt registry and experiment runner.
4. Integrate evaluation and the dashboard.
5. Optimize model choices, reasoning settings and pipeline structure.
6. Establish the permanent regression dataset.
7. Follow up separately on remaining language migrations and repository-wide conformance in CI.
