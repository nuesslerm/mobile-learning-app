---
status: open
area: accessibility
paths:
  - "frontend/libraries/orca-skin/src/adapters"
  - "frontend/libraries/tamagui-design-system/src/organisms/compact-navigation.tsx"
  - "frontend/libraries/tamagui-design-system/src/organisms/sheet-pager.tsx"
opened: 2026-12-31
last_verified: 2026-12-31
links:
  - "https://github.com/nuesslerm/mobile-learning-app/issues/141"
---

# On the web a control's `accessibilityState` reaches no one

React Native Web 0.21.4 does not turn `accessibilityState` into ARIA attributes: `createDOMProps` reads `aria-selected`,
`aria-checked`, `aria-expanded` and the like, and drops the state object. So a control that says
`accessibilityState={{ selected }}` is a tab or a button with no `aria-selected` in the page, and a screen reader on the
web cannot tell the selected one from the rest. Native is not affected.

Measured in the showcase flow tests (#141, C4): the tabs of `CompactTabs` and the dots of `SheetPager` carry
no `aria-selected` in the App and the Orca skin, while `SegmentedControl`, which sets `aria-selected` itself, carries
`true` and `false`. 114 lines under `frontend/libraries/*/src` set `accessibilityState`.

What was done: nothing in the app. The two showcase tests tell the selected tab and dot from the rest by how they are
painted.

Next: give each such control the `aria-*` attribute beside (or instead of) the state object, skin by skin, with a flow
test that reads the attribute; a lint rule that refuses a bare `accessibilityState` keeps it from coming back.
