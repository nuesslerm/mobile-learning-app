# Multi-Skin Showcase, `/ds-golden-tests`, and Settings Feature Split Design

**Date:** 2026-12-04  
**Scope:** Mobile Learning App (`frontend/mla-tamagui`, `@lib/skin`, `@lib/tamagui-skin`, `@lib/orca-skin`, `@feature/shell`, `clis/wf`, `clis/pipeline`)

---

## 1. Goals

1. **Expose & clarify skin visual verification:** Rename `/gallery` → `/ds-golden-tests` and add a **DS golden tests** entry in the app drawer (`AppDrawerContent`).
2. **Unify `/showcase` across skins:** Replace skin-specific showcase entry points (`tamagui-skin/src/adapters/showcase`, `orca-skin/src/adapters/showcase.tsx` `NoShowcase` stub) with one shared Showcase built over `@lib/skin` (`useSkin()`), preserving side-by-side `@expo/ui` counterparts and adding an inline skin switcher when multi-skin is compiled.
3. **Multi-skin compilation in dev & lab builds (app restart on global switch):** Compile both `App` (`tamagui`) and `Orca` (`orca`) skins together when running in dev builds (`NODE_ENV !== 'production'` / `__DEV__`) or `EXPO_PUBLIC_DEVICE_LAB=1` exports, while keeping production release builds (`NODE_ENV === 'production'` without `EXPO_PUBLIC_DEVICE_LAB=1`) strictly single-skin (`EXPO_PUBLIC_SKIN`). Allow switching skins:
   - inline inside `/showcase` (`App` | `Orca`) via `<SkinProvider>` preview wrapper, and
   - globally in `/settings/appearance` (`App` | `Orca`) by persisting the selected skin (`App` vs `Orca`) and **restarting the app** (`Updates.reloadAsync()` / `DevSettings.reload()` on native, `window.location.reload()` on web) — preserving static module exports per launch and full Tamagui compiler compatibility in single-skin production builds.
4. **Dissolve the planned settings feature package:** Split the coarse workspace package the planned settings feature package into five focused in-app hexagonal `ts-feature` modules (`appearance`, `profile`, `notifications`, `storage`, `about`), keeping the `/settings` navigator index & layout under `@feature/shell`.

---

## 2. Final Folder Tree

Per `docs/solutions/architecture/hexagonal-architecture-by-package-type.md`, every affected package and in-app feature takes the following final layout (moved/added paths annotated; unrelated existing files omitted with `…`):

```
frontend/libraries/skin/src/
├─ ports/
│  ├─ ui.ts                  (skin exports contract; static multi/single resolved via Metro)
│  ├─ layoutUi.ts            (Row, Stack box contract; BoxProps re-exported in index.ts)
│  └─ (remove showcaseUi.ts)
├─ core/
│  ├─ skinSelection.ts       (NEW: global SkinId = 'tamagui' | 'orca' store + persistence & availability helpers)
│  ├─ skinPreference.tsx     (ActiveSkinThemeProvider, SkinThemeBoundary)
│  ├─ gallery.tsx            (renamed UI copy "DS golden tests" / keeps GALLERY_SECTIONS & SkinGallery)
│  └─ showcase/              (NEW: pure @lib/skin Showcase catalog + useSkin() items + SkinShowcase UI)
│     ├─ catalog.ts
│     ├─ items/
│     │  ├─ index.ts
│     │  ├─ basics.tsx
│     │  ├─ inputs.tsx
│     │  ├─ surfaces.tsx
│     │  ├─ overlays.tsx
│     │  ├─ navigation.tsx
│     │  ├─ sheets.tsx
│     │  ├─ compactNavigation.tsx
│     │  ├─ glassPicker.tsx
│     │  └─ codingAgent.tsx
│     └─ SkinShowcase.tsx
└─ index.ts                  (exports SkinShowcase, useSkinSelection, etc.)

frontend/libraries/tamagui-skin/src/adapters/
├─ showcase/                 (REMOVED: moved to @lib/skin + Expo UI counterparts in @feature/shell)
└─ …

frontend/libraries/orca-skin/src/adapters/
├─ showcase.tsx              (REMOVED: NoShowcase deleted)
└─ …

frontend/mla-tamagui/
├─ app/
│  ├─ ds-golden-tests.tsx    (RENAMED from app/gallery.tsx; routes to SkinGallery)
│  ├─ (app)/(content)/
│  │  └─ showcase.tsx        (1-line re-export of @feature/shell/routes/showcase)
│  └─ settings/
│     ├─ _layout.tsx         (re-export @feature/shell/routes/settings/_layout)
│     ├─ index.tsx           (re-export @feature/shell/routes/settings/index)
│     ├─ appearance.tsx      (re-export @/features/appearance/routes/appearance)
│     ├─ profile.tsx         (re-export @/features/profile/routes/profile)
│     ├─ notifications.tsx   (re-export @/features/notifications/routes/notifications)
│     ├─ storage.tsx         (re-export @/features/storage/routes/storage)
│     └─ about.tsx           (re-export @/features/about/routes/about)
└─ features/
   ├─ settings/              (REMOVED workspace package)
   ├─ shell/src/
   │  ├─ ui/
   │  │  ├─ AppDrawerContent.tsx      (+ DrawerItemDsGoldenTests -> /ds-golden-tests)
   │  │  ├─ settings/
   │  │  │  ├─ SettingsIndexScreen.tsx (moved from the planned settings feature package)
   │  │  │  └─ SettingsRow.tsx         (moved from the planned settings feature package)
   │  │  ├─ showcase/
   │  │  │  ├─ ShowcaseRouteScreen.tsx (shell wrapper: Expo UI Compare slots, router, lab skin switcher)
   │  │  │  └─ expoCounterparts.tsx    (@expo/ui counterpart previews + Compare wrapper)
   │  │  └─ skin/
   │  │     ├─ SkinRoot.tsx   (multi-skin aware: subscribes to useSkinSelection() in dev/lab)
   │  │     ├─ labSkins.ts    (renamed/kept as multiSkins registry: tamagui + orca bundles)
   │  │     ├─ multiUi.tsx    (NEW: dev/lab proxy for @lib/skin/ui hooks + useSkin() components)
   │  │     └─ multiLayout.tsx(NEW: dev/lab proxy for @lib/skin/layout Row & Stack)
   │  └─ routes/
   │     ├─ showcase.tsx      (NEW: profiledRoute('shell/showcase', ShowcaseRouteScreen))
   │     └─ settings/
   │        ├─ _layout.tsx    (moved from the planned settings feature package)
   │        └─ index.tsx      (moved from the planned settings feature package)
   ├─ appearance/            (NEW in-app ts-feature)
   │  ├─ project.json
   │  ├─ index.ts
   │  ├─ domain/              (skin options metadata + __tests__/appearanceSkin.test.ts)
   │  ├─ ui/                  (AppearanceSettingsScreen.tsx + __tests__/renderBudgets.{data.ts,flow.test.tsx}, appearance.flow.test.tsx)
   │  └─ routes/              (appearance.tsx)
   ├─ profile/               (NEW in-app ts-feature)
   │  ├─ project.json
   │  ├─ index.ts
   │  ├─ domain/              (profileDefaults.ts + __tests__/profileDefaults.test.ts)
   │  ├─ ui/                  (ProfileSettingsScreen.tsx + __tests__/renderBudgets.{data.ts,flow.test.tsx})
   │  └─ routes/              (profile.tsx)
   ├─ notifications/         (NEW in-app ts-feature)
   │  ├─ project.json
   │  ├─ index.ts
   │  ├─ domain/              (notificationCategories.ts + __tests__/notificationCategories.test.ts)
   │  ├─ ui/                  (NotificationSettingsScreen.tsx + __tests__/renderBudgets.{data.ts,flow.test.tsx})
   │  └─ routes/              (notifications.tsx)
   ├─ storage/               (NEW in-app ts-feature)
   │  ├─ project.json
   │  ├─ index.ts
   │  ├─ domain/              (formatBytes.ts + __tests__/formatBytes.test.ts)
   │  ├─ ui/                  (StorageSettingsScreen.tsx + __tests__/renderBudgets.{data.ts,flow.test.tsx})
   │  └─ routes/              (storage.tsx)
   └─ about/                 (NEW in-app ts-feature)
      ├─ project.json
      ├─ index.ts
      ├─ domain/              (appInfo.ts + __tests__/appInfo.test.ts)
      ├─ ui/                  (AboutSettingsScreen.tsx + __tests__/renderBudgets.{data.ts,flow.test.tsx})
      └─ routes/              (about.tsx)
```

---

## 3. Detailed Architecture

### 3.1 Multi-Skin Compilation & Build Gating
- **Compile-time gate in `frontend/mla-tamagui/metro.config.js`:**
  ```js
  const multiSkin = process.env.NODE_ENV !== 'production' || process.env.EXPO_PUBLIC_DEVICE_LAB === '1';
  ```
  - When `multiSkin === false` (production release builds via `expo export` / `eas` without `EXPO_PUBLIC_DEVICE_LAB=1`):
    - `@lib/skin/ui` → `@lib/${singleSkin}-skin/adapters/ui` (via `moduleName.replace(...)`, single skin only).
    - `@lib/skin/layout` → `@lib/${singleSkin}-skin/adapters/layout/boxes` (single skin only).
    - Because `@feature/shell/labSkins` is only required behind `multiSkin` checks in `app/_layout.tsx`, `app/ds-golden-tests.tsx`, `ShowcaseRouteScreen.tsx`, and `SkinRoot.tsx`, the alternate skin package is dead-code-eliminated from production release bundles.
  - When `multiSkin === true` (dev server `expo start` or `EXPO_PUBLIC_DEVICE_LAB=1` exports):
    - `@lib/skin/ui` → the new `multiUi` in the shell skin folder
    - `@lib/skin/layout` → the new `multiLayout` in the shell skin folder
    - Both `tamaguiSkin` and `orcaSkin` are bundled and selectable at runtime.
  - In `frontend/libraries/flow-test-harness/src/adapters/vitest/flowTestConfig.ts`:
    - Default behavior (`FLOW_SKIN=tamagui` or `FLOW_SKIN=orca`) continues resolving `@lib/skin/ui` and `@lib/skin/layout` to the requested skin for fast isolated skin suites (`test:flow` & `test:flow:orca`).
    - When `FLOW_MULTI_SKIN === '1'` (or inside test suites exercising runtime switching via `multiUi` / `multiLayout` alias or direct skin provider tests), both skins are available simultaneously.

### 3.2 Whole-App Boot Skin Selection & Restart (`multiUi.tsx`, `multiLayout.tsx`, `bootSkin`, `SkinRoot.tsx`, `_layout.tsx`)
1. **Skin selection & restart coordinator (`frontend/libraries/skin/src/core/skinSelection.ts`):**
   - Defines `export type SkinId = 'tamagui' | 'orca'`, `ALL_SKINS`, `DESIGN_LABELS = { tamagui: 'App', orca: 'Orca' }`.
   - Provides `defaultSkinForEnv(rawSkin)`, `availableSkinsForBuild({ dev, deviceLab, buildSkin })`, reactive store state initialized to the active launch's `bootSkin`, and `registerSkinSwitchHandler(handler)` / `switchAppSkin(next: SkinId)`.
2. **Synchronous boot-skin storage (`features/shell/src/ui/skin/bootSkin.ts` & `bootSkin.native.ts`):**
   - Reads the persisted skin synchronously **once at startup**:
     - Web (`bootSkin.ts`): checks `?skin=tamagui|orca` in `window.location.search`, then `window.localStorage.getItem('mla.activeSkin')`, falling back to `defaultSkinForEnv(process.env.EXPO_PUBLIC_SKIN)`.
     - Native (`bootSkin.native.ts`): reads `new File(Paths.document, 'mla-active-skin.txt').textSync()` synchronously via `expo-file-system`, falling back to `defaultSkinForEnv(process.env.EXPO_PUBLIC_SKIN)`.
   - Persists & restarts on `switchAppSkin(next)`:
     - Web: writes `localStorage`, updates URL if `?skin=` was present, and calls `window.location.reload()`.
     - Native: writes `mla-active-skin.txt` synchronously (`writeSync` / directory create), and reloads via `Updates.reloadAsync()` when enabled or `DevSettings.reload()` in dev/Expo Go.
   - Changing the global skin in `/settings/appearance` is therefore a **clean app restart**, not an in-place live swap across mounted screens.
3. **`multiUi.tsx` & `multiLayout.tsx` (in `@feature/shell/src/ui/skin/`):**
   - Read `BOOT_SKIN` synchronously once from `bootSkin` / `LAB_SKINS[BOOT_SKIN]`.
   - Directly re-export `BOOT_SKIN`'s exact `ui` module exports (`Button`, `Text`, `ScreenHeader`, hooks, `RootProvider`, `ThemeProvider`, `skin`, `debugStores`, `skinName`) and `layout` boxes (`Row`, `Stack`).
   - Because `BOOT_SKIN` is immutable within a single launch, there is zero hook-order churn, zero dual-provider runtime overhead, and full behavior parity with single-skin builds.
4. **`app/_layout.tsx` & `SkinRoot.tsx`:**
   - `observeAppChrome()` in `app/_layout.tsx` checks `skinName === 'orca'` imported from `@lib/skin/ui` instead of hardcoding `process.env.EXPO_PUBLIC_SKIN === 'orca'`, so when the app restarts into Orca, iOS `Appearance.setColorScheme` switches to `systemTheme`.
   - `SkinRoot.tsx` continues wrapping `<ActiveSkinThemeProvider value={ThemeProvider}><SheetPresenceProvider ...><SkinProvider value={skin}>` from `@lib/skin/ui`.

### 3.3 Shared Showcase (`/showcase`)
- **Move core components & catalog to `@lib/skin/src/core/showcase/`:**
  - `ShowcaseScreen` (`SkinShowcase.tsx`) and all 24 items in `SHOWCASE_ITEMS` (`SHOWCASE_GROUPS`: `basics`, `inputs`, `surfaces`, `overlays`, `navigation`, `coding-agent`) use exclusively `@lib/skin`'s `useSkin()`, `Row`/`Stack` from `useSkin()`, `useSkinTheme()`, `Icon`, etc. — removing direct `@lib/tamagui-design-system` imports from the showcase core.
  - Items that compare against native `@expo/ui` controls render via a `renderComparison({ skinPreview, itemId, label, testID })` render slot passed in by `@feature/shell/src/ui/showcase/ShowcaseRouteScreen.tsx`.
  - `@expo/ui` counterparts & `ExpoHost` / `Compare` live in `@feature/shell/src/ui/showcase/expoCounterparts.tsx` (preserving `expo-glass-effect` in `GlassPickerItem` and `ShowcaseRouteScreen` picker pill).
  - `@lib/skin/src/core/showcase/SkinShowcase.tsx` accepts:
    - `selectedId`, `onSelect(id)`
    - `skinName: SkinId`, `availableSkins: readonly SkinId[]`, `onSelectSkin(skin)` (when `availableSkins.length > 1`, renders a segmented `App` | `Orca` control at the top of `/showcase`, `testID="ShowcaseSkinSwitch"`)
    - `onBack()`, `onOpenDrawer()`
    - optional native counterpart slot (`renderNativeCounterpart`) and overlay portal wrapper
- **Local preview vs Global switch:**
  - In **`/showcase`**: switching `App` / `Orca` wraps the `/showcase` screen in that skin (initially synced to the current active boot skin, and letting you flip `App` ↔ `Orca` right on `/showcase` via `<SkinProvider>` without silently overwriting the persisted app skin or restarting).
  - Wait: check if `/showcase` items also render identically via `useSkin()` across both skins — yes! Every showcase item renders via `useSkin()`.
  - Tapping `Open drawer` on the Navigation Drawer item works normally inside either skin.
- **Cleanup:**
  - Delete `frontend/libraries/tamagui-skin/src/adapters/showcase/` and `frontend/libraries/orca-skin/src/adapters/showcase.tsx`.
  - Remove `showcaseUi.ts` from `@lib/skin/ports/` and `./showcase` subpath export once `app/(app)/(content)/showcase.tsx` imports `@feature/shell/routes/showcase` directly (and remove `./showcase` from `metro.config.js` & `flowTestConfig.ts`).

### 3.4 `/ds-golden-tests` & Drawer Navigation
- Rename `gallery.tsx` → the route file `ds-golden-tests` under `app`.
- Update route screen title to `'DS golden tests'`, profiler key `'shell/ds-golden-tests'`, and `SkinGallery` header title from `'Skin gallery'` → `'DS golden tests'`.
- Keep `?section=`, `?scheme=light|dark`, and `?skin=tamagui|orca` (enabled whenever `__DEV__ || process.env.EXPO_PUBLIC_DEVICE_LAB === '1'`) working identically for visual regression screenshots and interactive inspection.
- In `frontend/mla-tamagui/features/shell/src/ui/AppDrawerContent.tsx`:
  - Add destination `{ label: 'DS golden tests', href: '/ds-golden-tests', icon: 'image', testID: 'DrawerItemDsGoldenTests' }` right below `'Design system'` (`/showcase`).
- Rename `tests/flow/gallery.flow.test.tsx` → `tests/flow/dsGoldenTests.flow.test.tsx` and update `tests/flow/renderBudgets.data.ts` key `'gallery'` → `'ds-golden-tests'`.

### 3.5 Splitting the planned settings feature package into In-App Features
- Delete `settings/` workspace package and remove `"the planned settings feature package": "workspace:*"` from `frontend/mla-tamagui/package.json`.
- Move `/settings` hub + stack layout into `@feature/shell`:
  - `features/shell/src/ui/settings/SettingsIndexScreen.tsx` & `SettingsRow.tsx`
  - `features/shell/src/routes/settings/_layout.tsx` & `features/shell/src/routes/settings/index.tsx`
  - `app/settings/_layout.tsx` & `app/settings/index.tsx` re-export `@feature/shell/routes/settings/*`.
- Create 5 in-app `ts-feature` folders under `frontend/mla-tamagui/features/` (registered in `features/feature-map.cjs` via `wf check --layout --write`), each with its `project.json` (`arch: { type: 'ts-feature' }`, matching `features/dashboards/project.json` targets so `layerScopedCoverage.test.ts` passes), pure `domain/` helpers + unit tests, `ui/` screen, `routes/` export, and `ui/__tests__/renderBudgets.flow.test.tsx`:
  1. `features/appearance`:
     - `domain/appearanceSkin.ts`: `DESIGN_NAMES`, `SKIN_OPTIONS` (`App` / `Orca`), helper formatting & unit test.
     - `ui/AppearanceSettingsScreen.tsx`: displays active design name; when `availableSkins.length > 1` (`__DEV__ || EXPO_PUBLIC_DEVICE_LAB === '1'`), renders `SegmentedControl` (`testID="AppearanceSettingsScreen-SkinControl"`) that persists the chosen skin (`App` | `Orca`) and calls `switchAppSkin(next)` to restart the app; otherwise shows the single-skin build hint.
  2. `features/profile`: `domain/profileDefaults.ts` (+ unit test), `ui/ProfileSettingsScreen.tsx`, `routes/profile.tsx`.
  3. `features/notifications`: `domain/notificationCategories.ts` (+ unit test), `ui/NotificationSettingsScreen.tsx`, `routes/notifications.tsx`.
  4. `features/storage`: `domain/formatBytes.ts` (+ unit test), `ui/StorageSettingsScreen.tsx`, `routes/storage.tsx`.
  5. `features/about`: `domain/appInfo.ts` (+ unit test), `ui/AboutSettingsScreen.tsx`, `routes/about.tsx`.
- Update cross-repo references cleanly:
  - Run `wf check --layout --write` to regenerate `features/feature-map.cjs`, depcruise tables, `clis/pipeline/data/{shard-weights.json,test-needs.json}`.
  - Update `clis/wf/src/infrastructure/perf.rs` (`RENDER_PACKAGES = &["mla-tamagui", "@feature/coding-agent"]`) and `clis/wf/tests/flow/surface.rs` & `clis/pipeline/src/infrastructure/{shard_weights,nx_ledger}.rs` unit tests referencing removed the planned settings feature package.
  - Update `tests/flow/renderBudgets.flow.test.tsx` (`OWNED_BY_A_FEATURE` includes `/settings/(about|appearance|notifications|profile|storage)\.tsx$`, while root `'settings/index'` is budgeted in `tests/flow/renderBudgets.data.ts`).

---

## 4. Verification Plan (Post-Implementation)

1. `wf check --layout --strict` and `pnpm run sync:check` + depcruise + oxlint across `mla-tamagui`, `@lib/skin`, `@lib/tamagui-skin`, `@lib/orca-skin`, `@feature/shell`, and all 5 new `features/*` projects.
2. Unit tests: `@lib/skin` (`showcase`, `skinSelection`, `gallery`), `mla-tamagui:test:unit`, `test:layer-coverage`, and all 5 split settings features' unit tests; plus Rust `cargo test -p wf --test flow surface` and `cargo test -p pipeline`.
3. Flow tests (`pnpm --filter mla-tamagui run test:flow` + `FLOW_SKIN=orca` + multi-skin flow tests for `/showcase` skin switching, `/ds-golden-tests` + drawer navigation, and `/settings/appearance` persisting chosen skin + invoking app restart).
4. Live visual verification via `EXPO_PUBLIC_DEVICE_LAB=1 pnpm exec expo export --platform web` + `wf browser` screenshots of:
   - Drawer showing `DS golden tests`
   - `/ds-golden-tests`
   - `/showcase` toggled between `App` and `Orca`
   - `/settings/appearance` selecting `Orca` and reloading into the `Orca` skin
   and confirming a production-like `NODE_ENV=production` single-skin export hides multi-skin controls.
