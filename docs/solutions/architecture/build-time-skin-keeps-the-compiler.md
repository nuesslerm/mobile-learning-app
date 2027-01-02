---
title: A skin chosen at build time keeps the compiler and drops the other skin
date: 2026-11-30
category: architecture
module: frontend/libraries/skin
problem_type: architecture_pattern
component: frontend
severity: high
applies_when:
  - "putting a seam between screens and a design system that an optimising compiler reads"
  - "adding an entry to the skin contract or a second implementation of it"
  - "a screen needs a look the contract does not name"
tags: [skin, tamagui, compiler, metro, tree-shaking, design-system, contract, flow-tests]
---

# A skin chosen at build time keeps the compiler and drops the other skin

## Context

The app has two looks, the Tamagui design system and the Orca one, behind one contract (`@lib/skin`). The first seam handed
the skin to screens through a React context: a screen called `useSkin()` and drew `skin.Row`, `skin.Button`. That is a
value known only when the app runs. Tamagui's compiler flattens a `XStack` or `YStack` into a plain view and hoists its
styles only where it can see, in the source, which component an element is. Behind `useSkin()` it saw none, so every
converted screen lost the optimisation, and both skins were in every bundle. The benchmark showed the runtime loss inside
the noise (145 ms against 149 ms, about 59 frames a second either way), but the owner's rule was that an abstraction
may not hide elements from the compiler at all (issue #106, decision 19).

## Guidance

Choose the skin when the app is built, and let screens import it statically.

- A screen imports boxes from `@lib/skin/layout` and every other entry from `@lib/skin/ui`. Those two modules hold only
  type declarations (`export declare const`), so they are the contract a screen is checked against.
- The bundler resolves them to the build's skin. Metro's `resolveRequest` maps `@lib/skin/ui` to
  `@lib/tamagui-skin/ui` or `@lib/orca-skin/ui` by `EXPO_PUBLIC_SKIN`; the flow harness does the same with an alias by
  `FLOW_SKIN`. The other skin is never imported, so it is not in the bundle.
- The Tamagui skin's boxes are `styled(XStack, { variants })` in a module that holds nothing else. The compiler evaluates
  the module a component is imported from, so it must load without the rest of the skin. Name box props so that no
  design-system shorthand shadows a variant (`fill` and `distribute`, not `grow` and `justify`).
  A variant that does carry a style prop's name must set the longhand (`paddingTop`, not `pt`), or Tamagui drops it, and
  the compiler's plan cache (`node_modules/.cache/tamagui`) hides the fix until it is removed.
- What must wrap the whole app is the skin's too: the root mounts `RootProvider` of `@lib/skin/ui`, which is Tamagui's
  provider in one skin and nothing in the other.
- When a screen needs more than the contract names, widen the contract with a named, optional look
  (`SheetProps.appearance`, `ButtonProps.look`) that one skin hands on unchanged and the other honours as far as it can.
  A look that only one screen has and no control carries is a plain view in the skin theme's colours.
- A part's test ids are part of the contract (`<testID>Handle`, `<testID>Content`, `<testID>Confirm`): the second skin
  must use the same ones, or journeys written against the first cannot run on it.

## Why This Matters

Measured on the same head: both skins in one bundle were 16,729,116 bytes; the Tamagui build is 13,768,994 (17.7 % less,
no Orca code, 408 hoisted styles) and the compiler flattens the screens' boxes again. Every flow test runs once per skin,
which is the parity proof: the Orca pass found a sheet without its handle button, tabs that did not state which is
selected, and a sheet that did not tell the app it was open.

Switching skin now means another build, not a setting. That was the owner's choice.

## When to Apply

- Before adding a runtime indirection (a context, a registry, a prop) between a screen and a component a compiler
  optimises: check what the compiler can still see.
- When a second implementation of a contract is cheaper to prove by running the same tests twice than by a separate
  conformance suite.

## Examples

A screen before and after:

```tsx
// before: known only at run time
const { Row, Text } = useSkin();

// after: resolved by the bundler to the build's skin
import { Row } from '@lib/skin/layout';
import { Text } from '@lib/skin/ui';
```

Running the second skin's pass over only the tests that can differ, so the stage stays inside its time limit:

```sh
FLOW_SKIN=orca vitest related ../libraries/orca-skin/src/index.ts ../libraries/orca-skin/src/adapters/ui.tsx --run
```

A test of one skin's own chrome says so, and is skipped under the other:

```ts
describe.runIf(flowSkin === 'tamagui')('the problem editor header on the native twin', () => { /* … */ });
```

## Related

- Issue #106, decisions 17 to 19, and items B1, X2 to X5, Z1.
- `docs/audits/2026-09-02-token-diet-decision-log.md` for the bundle and render numbers.
- `docs/solutions/architecture/hexagonal-architecture-by-package-type.md`: a `component-library` package may depend only
  on another, which is why a skin's sheet reports itself through the contract's `useAnnounceSheet` and not through the
  navigation library's store.
