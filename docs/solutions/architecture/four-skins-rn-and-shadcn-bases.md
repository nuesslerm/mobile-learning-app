---
title: "The rn and shadcn skins: plain React Native primitives, own palettes, Lucide path data for icons"
date: 2026-12-14
category: architecture
module: skin
problem_type: architecture_pattern
component: development_workflow
severity: medium
applies_when:
  - "Adding or changing an entry of the rn or shadcn skin, or adding a fifth skin"
tags: [skin, rn, shadcn, design-system]
---

# The rn and shadcn skins

Issue #134 added `@lib/rn-skin` and `@lib/shadcn-skin` beside tamagui and orca; each implements every entry of the `Skin` port.

**Decision (S0): no shadcn-for-React-Native library.** Both skins build on plain `react-native` views, `Pressable` and `Animated`; shadcn differs from rn only in tokens (zinc palette, 0.5rem radius, ring focus). A third-party port would add a dependency to vet, a license and a maintenance risk for components this repo restyles anyway.

**Icons.** `layout/iconNodes.ts` holds 106 Lucide icons (ISC) as path data, drawn with `react-native-svg`; no `lucide-react-native` import in the skin's own layout.

**Screens.** `adapters/screens/` carries the Orca-derived home, settings, chat, composer, session, workspace and source-control screens (MIT attribution kept in the file headers), re-pointed at the skin's own palette through `screens/compat.ts`. Restyling a screen means editing it there, never Orca's copy.

**Parity.** `tests/flow/skins.flow.test.tsx` asserts every skin implements every entry and that rn and shadcn borrow none from Orca. The two skins still take `useReducedMotion` and `useNativeHeaderHeight` from `@lib/orca-skin/ui` (hooks with no visual).

**The build with the skin picker.** Every skin brings its own theme, box styles and screen headers there too (decided 1 January 2027, #141 C3); until then rn and shadcn borrowed Orca's. `multiUi.tsx` and `multiLayout.tsx` in `features/shell` ask all skins on each render and take the chosen one's answer, so a switch keeps the page mounted. `tests/flow/app/skins/pickerBuildLooks.flow.test.tsx` compares the picker build with each skin's own build; a skin that gains a theme or box hook adds it to those tables.
