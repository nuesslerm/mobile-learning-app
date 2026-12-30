# Gate Figma fidelity on the web render

The app ships to iOS, so the simulator looks like the obvious reference for whether a generated Figma component is faithful. The gate is the **web render** instead: the web export showing one **showcase** item in one **showcase state**, alone on a bare page at its natural size. The generator reads the same page it is compared with, the capture is deterministic and runs in CI, and a simulator capture is neither. Simulator differences are reported and never fail the check.

A component passes when its Figma export differs from the web render in at most 0.2% of pixels. The threshold lives in the repo beside the fingerprints. It started at 1% and was tightened on 30 Dec 2026 from the pilot numbers: the largest of 320 judgements read 0.08%, and the smallest real defect seen (a header whose boxes sat a point off) read 0.22%.

## Consequences

- The showcase needs an isolated mode, the way Storybook shows a single story, so a capture is the component's own box with no cropping step.
- A screen built in the **exploration area** is checked by geometry, with no pixel threshold. It fails on overflow, overlapping siblings, clipped text, a changed component order after a skin switch or a tap target under 44 pt that the app's own skin draws larger (a target the app itself draws under 44 pt is listed and judges nothing: the check sees the drawn box and no hit slop), and when an instance's box differs by more than 4 px from the same component's box in the real screen in that skin. Each design system component therefore marks its root in the rendered page.
- A defect that exists only in the native render does not fail this gate. The simulator report is where it shows up.
