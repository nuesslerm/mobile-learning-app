# Four design systems behind one Skin port

Goal: `rn` (plain React Native + Expo) and `shadcn` (shadcn/ui look) skins implement every entry of `Skin` (`frontend/libraries/skin/src/ports/Skin.ts`) themselves, next to `tamagui` and `orca`. Tracking: issue #134.

Constraints
- `@lib/rn-skin` uses only react, react-native, react-native-svg, react-native-reanimated, expo-* and `@lib/skin`; no Tamagui, no lucide, no `@lib/orca-skin` import inside a group file.
- `@lib/shadcn-skin` is the same stack, styled after shadcn/ui: zinc neutral tokens, 0.5rem radius, 1px borders, ring focus, variant names default/secondary/outline/ghost/destructive.
- Dark is the default appearance; both light and dark palettes ship.

Done when: every group file exports its entries, the parity test shows no entry is still Orca's, and both skins compile for iOS.
