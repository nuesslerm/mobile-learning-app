# Multi-Skin Showcase, `/ds-golden-tests`, and Settings Feature Split Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rename `/gallery` to `/ds-golden-tests` with a drawer link, rewrite `/showcase` onto `@lib/skin` with an inline multi-skin switcher (`App` | `Orca`), support multi-skin compilation & restart-based whole-app skin switching in dev builds and `EXPO_PUBLIC_DEVICE_LAB=1` exports, and dissolve the planned settings feature package into five focused in-app hexagonal features (`appearance`, `profile`, `notifications`, `storage`, `about`) plus `/settings` index/layout in `@feature/shell`.

**Architecture:** `@lib/skin` owns the boot-skin selection coordinator (`skinSelection.ts`), `SkinGallery` (renamed `DS golden tests` UI copy), and the pure `@lib/skin` `SkinShowcase` UI (`core/showcase/`). When running in dev (`NODE_ENV !== 'production'` / `__DEV__`) or `EXPO_PUBLIC_DEVICE_LAB=1`, `metro.config.js` resolves `@lib/skin/ui` and `@lib/skin/layout` to boot-selected multi-skin entrypoints (`@feature/shell/multiUi`, `@feature/shell/multiLayout`) backed by synchronous storage (`bootSkin.ts` / `bootSkin.native.ts`), while changing the app-wide skin in `/settings/appearance` persists the choice and restarts the app (`Updates.reloadAsync()` / `DevSettings.reload()` on native, `window.location.reload()` on web). Production release builds resolve statically to `@lib/${EXPO_PUBLIC_SKIN}-skin`. the planned settings feature package is removed in favor of `@feature/shell` (settings index & layout) and five `ts-feature` directories under `frontend/mla-tamagui/features/`.

**Tech Stack:** TypeScript, React Native, Expo Router 58, Tamagui 3 (`@lib/tamagui-skin`), Orca (`@lib/orca-skin`), `@expo/ui`, Metro, Vitest (`flowTestConfig`), `dependency-cruiser`, `oxlint`, Rust (`clis/wf`, `clis/pipeline`).

---

### Task 1: Reactive Skin Selection Store & Multi-Skin Helper in `@lib/skin`

**Files:**
- Create: `frontend/libraries/skin/src/core/skinSelection.ts`
- Create: `frontend/libraries/skin/src/core/__tests__/skinSelection.test.ts`
- Modify: `frontend/libraries/skin/src/index.ts`

- [ ] **Step 1: Write unit tests for `skinSelection.ts`**

Create `frontend/libraries/skin/src/core/__tests__/skinSelection.test.ts`:
```ts
import { afterEach, describe, expect, it } from 'vitest';

import {
  availableSkinsForBuild,
  defaultSkinForEnv,
  DESIGN_LABELS,
  getSkinSelection,
  resetSkinSelection,
  selectSkin,
} from '../skinSelection';

describe('skinSelection', () => {
  afterEach(() => {
    resetSkinSelection('tamagui');
  });

  it('defaults to tamagui unless EXPO_PUBLIC_SKIN is orca', () => {
    expect(defaultSkinForEnv(undefined)).toBe('tamagui');
    expect(defaultSkinForEnv('tamagui')).toBe('tamagui');
    expect(defaultSkinForEnv('orca')).toBe('orca');
  });

  it('exposes both skins in dev or device-lab builds and only build skin in production releases', () => {
    expect(availableSkinsForBuild({ dev: true, deviceLab: false, buildSkin: 'tamagui' })).toEqual(['tamagui', 'orca']);
    expect(availableSkinsForBuild({ dev: false, deviceLab: true, buildSkin: 'orca' })).toEqual(['tamagui', 'orca']);
    expect(availableSkinsForBuild({ dev: false, deviceLab: false, buildSkin: 'tamagui' })).toEqual(['tamagui']);
    expect(availableSkinsForBuild({ dev: false, deviceLab: false, buildSkin: 'orca' })).toEqual(['orca']);
  });

  it('updates selected skin and maps friendly labels', () => {
    expect(DESIGN_LABELS).toEqual({ tamagui: 'App', orca: 'Orca' });
    expect(getSkinSelection()).toBe('tamagui');
    selectSkin('orca');
    expect(getSkinSelection()).toBe('orca');
  });
});
```

- [ ] **Step 2: Run unit test to verify it fails**

Run: `pnpm --filter @lib/skin test`
Expected: FAIL (`Cannot find module '../skinSelection'`)

- [ ] **Step 3: Implement `frontend/libraries/skin/src/core/skinSelection.ts` and export from `index.ts`**

Write `frontend/libraries/skin/src/core/skinSelection.ts`:
```ts
import { useSyncExternalStore } from 'react';

export type SkinId = 'tamagui' | 'orca';

export const DESIGN_LABELS: Record<SkinId, string> = {
  tamagui: 'App',
  orca: 'Orca',
};

export const ALL_SKINS: readonly SkinId[] = ['tamagui', 'orca'] as const;

export function defaultSkinForEnv(rawSkin: string | undefined): SkinId {
  return rawSkin === 'orca' ? 'orca' : 'tamagui';
}

export function availableSkinsForBuild(options: {
  dev: boolean;
  deviceLab: boolean;
  buildSkin: SkinId;
}): readonly SkinId[] {
  return options.dev || options.deviceLab ? ALL_SKINS : [options.buildSkin];
}

let currentSkin: SkinId = defaultSkinForEnv(process.env.EXPO_PUBLIC_SKIN);
const listeners = new Set<() => void>();

export function getSkinSelection(): SkinId {
  return currentSkin;
}

export function selectSkin(next: SkinId): void {
  if (currentSkin === next) return;
  currentSkin = next;
  for (const listener of listeners) listener();
}

export function resetSkinSelection(next: SkinId = defaultSkinForEnv(process.env.EXPO_PUBLIC_SKIN)): void {
  currentSkin = next;
  for (const listener of listeners) listener();
}

export function subscribeSkinSelection(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function useSkinSelection(): SkinId {
  return useSyncExternalStore(subscribeSkinSelection, getSkinSelection, getSkinSelection);
}
```
Export `SkinId`, `ALL_SKINS`, `DESIGN_LABELS`, `defaultSkinForEnv`, `availableSkinsForBuild`, `getSkinSelection`, `selectSkin`, `resetSkinSelection`, `subscribeSkinSelection`, `useSkinSelection` plus `BoxProps` type (`export type { BoxProps } from './ports/layoutUi';`) from `frontend/libraries/skin/src/index.ts`.

- [ ] **Step 4: Run `@lib/skin` tests & typecheck**

Run: `pnpm --filter @lib/skin test && pnpm --filter @lib/skin typecheck && pnpm --filter @lib/skin lint`
Expected: PASS

---

### Task 2: Move Shared `SkinShowcase` into `@lib/skin` Using `useSkin()`

**Files:**
- Create: `frontend/libraries/skin/src/core/showcase/catalog.ts`
- Create: `frontend/libraries/skin/src/core/showcase/items/{basics,inputs,surfaces,overlays,navigation,sheets,compactNavigation,glassPicker,codingAgent,index}.tsx`
- Create: `frontend/libraries/skin/src/core/showcase/SkinShowcase.tsx`
- Create: `frontend/libraries/skin/src/core/__tests__/SkinShowcase.test.tsx`
- Modify: `frontend/libraries/skin/src/index.ts`
- Delete: `frontend/libraries/skin/src/ports/showcaseUi.ts`
- Delete: `frontend/libraries/tamagui-skin/src/adapters/showcase/` (entire folder)
- Delete: `frontend/libraries/orca-skin/src/adapters/showcase.tsx`
- Modify: `frontend/libraries/tamagui-skin/package.json` & `frontend/libraries/orca-skin/package.json` (remove `./showcase` export)

- [ ] **Step 1: Create `catalog.ts` and item components built purely from `useSkin()` + `@lib/skin` (`SkinThemeBoundary`, `AppearancePreferenceContextProvider`)**
  - Every `SHOWCASE_ITEMS` entry matches existing ids (`text`, `badge`, `button`, `icon-button`, `icon`, `separator`, `spinner`, `text-field`, `switch`, `segmented-control`, `chip`, `card`, `list`, `stat-tile`, `alert-dialog`, `prompt-dialog`, `sheet`, `glass-picker`, `compact-navigation`, `drawer`, `code-block`, `markdown`, `diff-view`, `composer`) and groups (`basics`, `inputs`, `surfaces`, `overlays`, `navigation`, `coding-agent`).
  - Pass `ShowcaseItemContext` (`renderComparison`, `onOpenDrawer`, `openExternalUrl`) via props / React context so native `@expo/ui` counterparts & navigation actions are injected cleanly by the shell without adding `@expo/ui` or `expo-router` dependencies to `@lib/skin`.
  - In `SkinShowcase`: when `availableSkins.length > 1`, render a `SegmentedControl` (`testID="ShowcaseSkinSwitch"`, options `[{ value: 'tamagui', label: 'App' }, { value: 'orca', label: 'Orca' }]`) inside the header area alongside the `Browse components` button (`testID="ShowcaseItemButton"`).
  - Use `<skin.Sheet>` + `<skin.SheetScroll>` + `<skin.SheetHeader>` directly for item picker, sheet examples, compact page sheet, and glass approval picker (`useAppearancePreference` dark override via `AppearancePreferenceContextProvider` + `SkinThemeBoundary` so both Tamagui and Orca render dark glass sheet styling properly).

- [ ] **Step 2: Write unit tests for `SkinShowcase` catalog & exports**

Create `frontend/libraries/skin/src/core/__tests__/SkinShowcase.test.tsx` verifying every group has items, every item has unique `id`, and rendering under mock `Skin` shows `SkinShowcase` catalog metadata cleanly.

- [ ] **Step 3: Clean up deleted per-skin showcase files**

Remove `frontend/libraries/tamagui-skin/src/adapters/showcase/`, `frontend/libraries/orca-skin/src/adapters/showcase.tsx`, `frontend/libraries/skin/src/ports/showcaseUi.ts`, and `./showcase` package exports from `skin`, `tamagui-skin`, and `orca-skin`.

- [ ] **Step 4: Typecheck & lint `@lib/{skin,tamagui-skin,orca-skin}`**

Run: `pnpm --filter @lib/skin test && pnpm --filter @lib/skin typecheck && pnpm --filter @lib/tamagui-skin typecheck && pnpm --filter @lib/orca-skin typecheck`
Expected: PASS

---

### Task 3: Boot-Skin Multi-Skin Entrypoints & Shell Integration (`bootSkin`, `multiUi.tsx`, `multiLayout.tsx`, `SkinRoot.tsx`, `metro.config.js`, `ShowcaseRouteScreen.tsx`, `AppDrawerContent.tsx`, `/ds-golden-tests`)

**Files:**
- Create: `bootSkin.ts` & `bootSkin.native.ts`
- Create: `multiUi.tsx`
- Create: `multiLayout.tsx`
- Modify: `frontend/mla-tamagui/features/shell/src/ui/skin/labSkins.ts` & `SkinRoot.tsx`
- Modify: `frontend/mla-tamagui/features/shell/package.json` (add `"./multiUi"`, `"./multiLayout"` exports)
- Modify: `frontend/mla-tamagui/metro.config.ts` (resolve `@lib/skin/ui` & `@lib/skin/layout` to `multiUi`/`multiLayout` when `NODE_ENV !== 'production' || EXPO_PUBLIC_DEVICE_LAB === '1'`; drop `@lib/skin/showcase` special case)
- Modify: `frontend/libraries/flow-test-harness/src/adapters/vitest/flowTestConfig.ts` (drop `@lib/skin/showcase` alias)
- Modify: `frontend/mla-tamagui/app/_layout.tsx` (use `skinName` from `@lib/skin/ui` in `observeAppChrome()`, register `bootSkin` switch handler)
- Create: `expoCounterparts.tsx`
- Create: `ShowcaseRouteScreen.tsx`
- Create: `showcase.tsx`
- Modify: `frontend/mla-tamagui/app/(app)/(content)/showcase.tsx` (re-export `@feature/shell/routes/showcase`)
- Rename & update: `gallery.tsx` → `ds-golden-tests.tsx` (allow `?skin=` when `__DEV__ || EXPO_PUBLIC_DEVICE_LAB === '1'`; title `'DS golden tests'`)
- Modify: `frontend/libraries/skin/src/core/gallery.tsx` (`title="DS golden tests"` default header copy)
- Modify: `frontend/mla-tamagui/features/shell/src/ui/AppDrawerContent.tsx` (add `{ label: 'DS golden tests', href: '/ds-golden-tests', icon: 'image', testID: 'DrawerItemDsGoldenTests' }`)

- [ ] **Step 1: Write `bootSkin.ts` / `bootSkin.native.ts`, `multiUi.tsx`, `multiLayout.tsx`, and update `labSkins.ts`, `SkinRoot.tsx`, `app/_layout.tsx`, `metro.config.js`, and `flowTestConfig.ts`**
  - Synchronously resolve `BOOT_SKIN` once at startup (web: `?skin=` then `localStorage`; native: `expo-file-system` `File(Paths.document, 'mla-active-skin.txt').textSync()`; fallback `defaultSkinForEnv`).
  - `multiUi.tsx` re-exports `LAB_SKINS[BOOT_SKIN].ui` directly (`Button`, `Text`, hooks, `RootProvider`, `ThemeProvider`, `skin`, `skinName`, `debugStores`); `multiLayout.tsx` re-exports `LAB_SKINS[BOOT_SKIN].layout` (`Row`, `Stack`).
  - Persist & reload via `Updates.reloadAsync()` / `DevSettings.reload()` on native, `window.location.reload()` on web when `switchAppSkin(next)` is called.

- [ ] **Step 2: Build `ShowcaseRouteScreen.tsx` & `expoCounterparts.tsx` in `@feature/shell` and wire `/showcase` + `/ds-golden-tests` + drawer link**
  - `/showcase` wraps `SkinShowcase` in `<ShowcaseSkin name={previewSkin}>` (loaded via `labSkins` when multi-skin enabled; static build skin otherwise), supplies `@expo/ui` counterparts & `Compare` slot + `expo-glass-effect` picker button, `?item=` & `?skin=` params, drawer trigger, and external links via `Linking.openURL`.

- [ ] **Step 3: Check `@feature/shell` lint, depcruise & unit tests**

Run: `pnpm --filter @feature/shell typecheck && pnpm --filter @feature/shell lint && pnpm --filter @feature/shell test`
Expected: PASS

---

### Task 4: Dissolve the planned settings feature package into In-App Features & `/settings` Index in `@feature/shell`

**Files:**
- Create in `@feature/shell`:
  - `SettingsRow.tsx`
  - `SettingsIndexScreen.tsx`
  - `_layout.tsx`
  - `index.tsx`
- Create in-app features under `frontend/mla-tamagui/features/`:
  - `appearance/{project.json,index.ts,domain/appearanceSkin.ts,domain/__tests__/appearanceSkin.test.ts,ui/AppearanceSettingsScreen.tsx,ui/__tests__/{renderBudgets.data.ts,renderBudgets.flow.test.tsx},routes/appearance.tsx}`
  - `profile/{project.json,index.ts,domain/profileDefaults.ts,domain/__tests__/profileDefaults.test.ts,ui/ProfileSettingsScreen.tsx,ui/__tests__/{renderBudgets.data.ts,renderBudgets.flow.test.tsx},routes/profile.tsx}`
  - `notifications/{project.json,index.ts,domain/notificationCategories.ts,domain/__tests__/notificationCategories.test.ts,ui/NotificationSettingsScreen.tsx,ui/__tests__/{renderBudgets.data.ts,renderBudgets.flow.test.tsx},routes/notifications.tsx}`
  - `storage/{project.json,index.ts,domain/formatBytes.ts,domain/__tests__/formatBytes.test.ts,ui/StorageSettingsScreen.tsx,ui/__tests__/{renderBudgets.data.ts,renderBudgets.flow.test.tsx},routes/storage.tsx}`
  - `about/{project.json,index.ts,domain/appInfo.ts,domain/__tests__/appInfo.test.ts,ui/AboutSettingsScreen.tsx,ui/__tests__/{renderBudgets.data.ts,renderBudgets.flow.test.tsx},routes/about.tsx}`
- Update `frontend/mla-tamagui/app/settings/{_layout,index,appearance,profile,notifications,storage,about}.tsx`
- Delete `settings/` and remove `"the planned settings feature package"` from `frontend/mla-tamagui/package.json`
- Update instructions if needed (`.agents/`? Wait: only if `.agents/` lists the planned settings feature package — `.agents/instructions/frontend/mla-tamagui/features.md`)
- Update `clis/wf/src/infrastructure/perf.rs`, `clis/wf/tests/flow/surface.rs`, `clis/pipeline/src/infrastructure/{shard_weights,nx_ledger}.rs`
- Run `wf check --layout --write` and `pnpm run sync:agent-config` (if instructions edited)

- [ ] **Step 1: Move `SettingsIndexScreen`, `SettingsRow`, `settings/_layout`, and `settings/index` into `@feature/shell`**
  - Update `SettingsIndexScreen` so the Appearance row's `value` shows the active skin's `appearanceName` (automatically reactive via `useSkinTheme()`!).

- [ ] **Step 2: Create the 5 in-app `ts-feature` folders with domain logic, unit tests, UI screens, routes, and route render budgets**
  - `AppearanceSettingsScreen.tsx`: uses `useSkinSelection()`, `switchAppSkin()`, and `availableSkinsForBuild(...)`; renders a `SegmentedControl` (`testID="AppearanceSettingsScreen-SkinControl"`, `App` | `Orca`) in dev & `EXPO_PUBLIC_DEVICE_LAB=1` builds that persists the selection and triggers app restart, and falls back cleanly to single-skin label in single-skin releases.
  - Preserve all existing `testID`s on Profile, Notifications, Storage, and About screens so existing e2e / screen contracts keep passing cleanly.

- [ ] **Step 3: Delete `features/settings/`, re-point `app/settings/*.tsx`, update `RENDER_PACKAGES` & Rust tests, and run `wf check --layout --write`**

Run: `wf check --layout --write && wf check --layout --strict`
Expected: PASS

---

### Task 5: Update Flow Tests, Add Multi-Skin Switching Tests, and Visually Verify Everything

**Files:**
- Rename & update: `gallery.flow.test.tsx` → `dsGoldenTests.flow.test.tsx`
- Update: `frontend/mla-tamagui/tests/flow/renderBudgets.data.ts` (`ds-golden-tests`, `showcase`, `settings/index`) & `renderBudgets.flow.test.tsx` (`OWNED_BY_A_FEATURE`)
- Update & expand: `frontend/mla-tamagui/tests/flow/testing/design-system/showcase.flow.test.tsx` (test both skins + switching skins inline when multi-skin enabled)
- Update: `frontend/mla-tamagui/tests/flow/app/shell/appDrawer.flow.test.tsx` (verify `DrawerItemDsGoldenTests` navigates to `/ds-golden-tests`)
- Create: `appearance.flow.test.tsx` (test switching app skin between `App` and `Orca` in `/settings/appearance` under multi-skin mode persists the choice and triggers the restart handler)
- Verify unit, flow, lint, depcruise, typecheck, Rust tests, and capture Playwright/wf-browser screenshots of Drawer, `/ds-golden-tests`, `/showcase` (both skins), and `/settings/appearance` (reloading into Orca), plus verify single-skin production export hides switchers.
