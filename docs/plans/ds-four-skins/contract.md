# Contract

- One file per entry group: `frontend/libraries/<skin>-skin/src/adapters/groups/<group>.tsx` exports `<group>Entries: Partial<Skin>` with exactly the keys listed in its unit. `src/index.ts` already spreads every group over `orcaSkin`; do not edit it (except the theme unit).
- A unit may add helper files under `src/adapters/<group>/` and one test `src/adapters/groups/__tests__/<group>.test.tsx` (Given/When/Then names) asserting every key is a defined function or component and is not the same reference as `orcaSkin[key]`.
- Component props come from the port types exported by `@lib/skin` (`import type { ButtonProps } from '@lib/skin'`; ports live in `frontend/libraries/skin/src/ports/*.ts`). Colors and scheme come from `useSkinTheme()` (`@lib/skin`); never hard-code a palette inside a component.
- Theme unit exports `<Name>ThemeProvider` and `<Name>RootProvider` from `src/adapters/theme/providers.tsx`, wired into `src/index.ts`; the scheme follows `useAppearancePreference()` and defaults to dark.
- Behaviour parity: read the same entry in `frontend/libraries/orca-skin/src/adapters/` for behaviour (testIDs, accessibility roles, props handled); only the look and the primitives differ. Keep every `testID` Orca sets.
- No `console.*`; comments only for a non-obvious why. No `vi.mock`.
- Gate for every unit: `cd frontend/libraries/<skin>-skin && pnpm exec tsc --noEmit && pnpm exec vitest run src/adapters/groups/__tests__/<group>.test.tsx`.
