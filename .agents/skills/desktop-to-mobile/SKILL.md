---
name: desktop-to-mobile
description: Adapt a desktop Figma screen or flow for touch, or review an existing mobile adaptation for layout, reach, overflow and navigation. Use for desktop-to-mobile design work.
---

# Desktop to mobile

Local adaptation based on the public preview of [Desktop to Mobile by Sianotte](https://www.figma.com/community/skill/72495/desktop-to-mobile). The checks below are specific to this repository.

## Preserve the task

Inspect the starting screen, its states, components and prototype links. List the primary task, supporting information, actions and data that must survive. Identify anything relying on hover, a keyboard shortcut, drag or simultaneous panes.

Use the requested device and orientation. For the landscape code reader start at 844 × 390 pt on iPhone 13 Pro. Otherwise use the product’s supported sizes or a 390 pt portrait baseline. State assumptions.

## Adapt the structure

- Preserve brand, type hierarchy, content and component states. Reflow the layout before shrinking type. Keep simultaneous panes where comparison matters and give each its own scroll area.
- Move common actions to the reachable edge. Provide a tap alternative to gestures and a visible way back. Test the actual hit regions and keep touch targets separate.
- Let long content grow or scroll. Check the last line under floating controls, the keyboard if present, device cutouts and the home indicator. Test both short and long labels, multiline values and larger text.
- Preserve the user’s place across reflow, detail views and interruptions. Derive minimap and scroll indicators from the currently rendered content and viewport.
- For the reader, keep code metrics stable across Explanation transitions. Compare column balance, wrapping and meaningful breakpoints with real code. Exercise History, forks, settings and pending answers.

## Deliver and verify

For a review, report observed failures and propose a revised layout without editing. For an authorized conversion, work beside the original frame, reuse existing components, reconnect interactions and retain all source states. Respect the repository’s edit hold.

Compare before and after at the intended size. Walk the primary task and recovery path. Report the frame links, retained actions, changed interactions, tested sizes and remaining physical-device checks.
