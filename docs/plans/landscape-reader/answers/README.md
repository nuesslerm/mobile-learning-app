# R2b and R2c · Answer arrival and reading

iPhone 14 Pro simulator, landscape 852 × 393 pt, iOS 27.0, Expo Go 58.0.7. Both recordings used the production-mode reader-only Metro bundle, route `/reader`, at 78aaef698 plus the reader changes in this commit. The user explicitly selected the synthetic examples. These runs exercise presentation. R3 covers model output. Each pair shows Figma on the left and iOS on the right, one pixel per point.

## [Watch the two arrival orders](arrival.mp4)

Run `run-a19c0062f6064cb3` starts with [one prompt](start.png). Tap plus, then choose Word Ladder II. The [inferred task](inferred.png) appears in Explanation. [The explanation arrives](explanation-first.png) before [the code](naive.png). The original shows 1/1 even after the fork icon appears. Scroll to the costs, minimize, then reopen. The explanation stays at the same offset.

From Add choose New problem, then the Two Sum demo. [Code arrives first](code-first.png). The question stays in place and the answer fills the right pane at 1/1. This comparison uses Two Sum for the code-first state where the reference uses a connectivity exercise. Returning or minimizing remains available while content streams. The Figma intermediate frames omit the controls.

## [Watch independent scrolling and Focus](reading.mp4)

Run `run-2c70a455c8e6b317` starts with Focus off. Select the parent-link solution. Scroll the code and then the walkthrough. The untouched pane stays still each time. Turn on Focus, return to [the original](explanation.png) and open the lookup improvement. [Focus](focus.png) comes back automatically. Minimize, return and switch it off.

The iOS comparison uses the lookup improvement for Focus where Figma shows a follow-up. Both use a folded context row. The visible lookup block and fold in the first 425 × 132 pt were pixel-identical before, during and after the two-column view. The following function starts in the second column when minimized. On return the original split is restored. The previous and next controls stay horizontal. The five-button rail uses the same dimensions in both modes.

The diagram derives its nodes from the two example paths. Longer, unrelated or enlarged examples retain full text. The walkthrough wraps before the side rail and can scroll clear of the lower navigation. Text, system cutout, code formatting and highlighted ranges differ from the drawing. The question, answer, example, takeaway, walkthrough and costs retain their order.

17 reader flows and 26 unit tests passed, including both arrival orders, persistence of the selected view and fallback examples. Type checking and lint passed. The separate metrics endpoint returned HTTP 400. The recordings and comparisons are included here.
