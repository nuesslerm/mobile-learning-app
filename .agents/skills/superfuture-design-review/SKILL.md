---
name: superfuture-design-review
description: Critique a Figma prototype, screenshot, or implemented UI. Rank issues by user impact, give specific fixes and identify what to keep. Use for a Superfuture review or a pre-release design critique.
---

# Superfuture design review

Local adaptation of Joey Primiani’s [Community skill](https://www.figma.com/community/skill/65434/superfuture-design-review) and [published rubric](https://github.com/Superfuture/design-review/tree/d4d2609b53fccb475d11490e2c6261e5eb2f0c5d/design-review/skills/design-review). Use this local procedure without analytics or activation.

## Inspect the experience

1. Name the user’s goal, target device, viewing conditions and the path under review. Read existing design decisions. Preserve deliberate constraints, including density in a code reader.
2. Inspect the actual frames at target size. In a prototype follow the main action, interrupt it, recover and return. Include loading, long text, failure, empty and selected states when available. Record the frame or file and the exact action for each failure. Distinguish observed behavior from predictions.
3. Check what draws the eye first. Compare typography, line breaks, alignment, spacing, icon treatment and terminology across adjacent states. Check whether each action does what its label promises.
4. Measure the interactive bounds separately from the visible glyph. Flag iOS targets below 44 × 44 pt for inspection. Check contrast against the composited background, including idle glass over text. Use 4.5:1 for normal text and 3:1 for large text and essential graphics. Check focus order, accessible names, reduced motion and text enlargement when the runtime permits.
5. Check rotation, safe areas, scroll limits and whether a transition displaces the content being read. Inspect consistency with the app’s components and tokens.

## Return a decision

Lead with the single most valuable change. Group distinct root causes by severity.

- **Blocking** means a required task is impossible or inaccessible.
- **Important** means the user can finish but loses context, makes likely errors or has to work around the UI.
- **Polish** means a small refinement without a material effect on task completion.

For each issue give the location, observed evidence, user consequence, smallest concrete fix and a retest. Include strengths worth preserving and unverified checks. Never invent measurements or claim a device test from a screenshot.

Review only by default. When edits are requested, respect repository edit holds, preserve unrelated flows, and repeat the affected checks after editing.
