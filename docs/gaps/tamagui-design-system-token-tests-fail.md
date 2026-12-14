---
status: open
area: tamagui-design-system
paths:
  - "frontend/libraries/tamagui-design-system/src/core/theme/tokens.ts"
  - "frontend/libraries/tamagui-design-system/src/core/theme/__tests__/tokens.unit.test.ts"
  - "frontend/libraries/tamagui-design-system/src/core/theme/__tests__/tamaguiConfig.unit.test.ts"
opened: 2026-12-14
last_verified: 2026-12-14
links: []
---
# Four token tests in tamagui-design-system fail

## What is broken

`pnpm --filter @lib/tamagui-design-system exec vitest run` fails four tests: the radius transcription (`radius.none` is undefined), the preset colors (`ios-native_light.transparent` is undefined), and the config's `space` and `radius` (no `0.5`, no `none` key). The Tabs and chart suites also fail to load.

## Why blocked

Not blocked. The files these tests read were last changed in b5ddf7322 (the ts-lib refactor), before issue 134; the dark-default change touched only `presetThemeStore.ts`.

## What unblocks it

Either restore the transcribed keys in `tokens.ts` or update the tests to the tokens the package now defines.
