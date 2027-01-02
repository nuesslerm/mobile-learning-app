import { shorthands } from '@tamagui/shorthands/v4';

// From core, not `../primitives`: Tamagui's compiler evaluates this file in Node, where component packages cannot load.
import { createFont, createTamagui } from '@tamagui/core';

import { v4Fonts, v4Media, v4Settings, v4Tokens } from './config/v4Defaults';

import { fonts, pixels } from './fonts';
import { themes } from './themes';
import { tokens } from './tokens';

/**
 * The design system owns the Tamagui config, and the app imports it.
 *
 * This has to be a single declaration. Tamagui types shorthands, theme tokens
 * and animation names through a `declare module '@tamagui/core'` augmentation, and
 * TypeScript MERGES duplicate augmentations rather than letting the nearest
 * one win. When the app declared one from `createTamagui(defaultConfig)` and
 * this library declared another from the raw `defaultConfig`, the merge lost
 * the resolved animation names -- so `animation="quick"` type-errored from the
 * app while typechecking clean inside the library. One config, one
 * augmentation, no divergence.
 *
 * Starts from Tamagui's own defaults rather than a bespoke token set: the
 * point of this app is to see what Tamagui feels like unmodified. The design
 * system's transcribed tokens, themes and fonts override the defaults; token
 * groups merge with (rather than replace) the defaults because existing
 * components still reference the default numeric size/radius keys.
 */
// Tamagui 3 spells a half step `0-5`, where the token files write `0.5`.
type Dashed<K> = K extends `${infer Whole}.${infer Half}` ? `${Whole}-${Half}` : K;
const keyed = <T extends Record<string | number, unknown>>(group: T) =>
  Object.fromEntries(Object.entries(group).map(([key, value]) => [key.replace('.', '-'), value])) as {
    [K in keyof T as Dashed<`${K & (string | number)}`>]: T[K];
  };

// Tamagui 2 spread its defaults (`$4`, `$1.5`) and then these files (`4`, `1.5`) into one object. JavaScript lists whole-number
// keys first, so on a whole step the default was read last and won, and on any other shared key (`1.5` is 6 here, 4 there) the file won.
const merged = <Own extends Record<string | number, unknown>, Defaults extends Record<string, unknown>>(own: Own, defaults: Defaults) => {
  const files = keyed(own);
  const notWhole = Object.fromEntries(Object.entries(files).filter(([key]) => !/^\d+$/.test(key)));
  return { ...files, ...defaults, ...notWhole } as typeof files & Defaults;
};

// Tamagui 2 sized a control from one size token: its height, and the space, radius and font step of the same name.
const controlSize = (step: '2' | '3' | '4' | '5' | '6') => ({
  fontSize: step,
  controlFontSize: step,
  paddingInline: step,
  paddingBlock: '0',
  gap: step,
  radius: step,
  // Tamagui 3 adds the frame's 1px border on each side to this height.
  px: { height: v4Tokens.size[step] - 2, icon: v4Fonts.body.size[step], square: v4Tokens.size[step] - 2 },
});

// A shorthand wins over a variant of its name: with `grow` (flexGrow) in the list, the skin's `<Text grow>` took no width.
const { grow: _flexGrow, ...ownShorthands } = shorthands;

export const tamaguiConfig = createTamagui({
  sizing: {
    default: 'md',
    // `md` is the size Tamagui 3's controls fall back to; it is the old default, step 4.
    sizes: { md: controlSize('4'), '2': controlSize('2'), '3': controlSize('3'), '4': controlSize('4'), '5': controlSize('5'), '6': controlSize('6') },
  },
  media: v4Media,
  shorthands: ownShorthands,
  settings: v4Settings,
  tokens: {
    space: merged(tokens.space, v4Tokens.space),
    size: merged(tokens.size, v4Tokens.size),
    radius: merged(tokens.radius, v4Tokens.radius),
    zIndex: merged(tokens.zIndex, v4Tokens.zIndex),
  },
  themes,
  fonts: { heading: createFont({ ...v4Fonts.heading, lineHeight: pixels(v4Fonts.heading.lineHeight) }), ...fonts },
});

/**
 * Tamagui's build-time config loader looks for `default` or `config`, not an
 * arbitrary named export. Without this it evaluated the module to null, logged
 * `Missing "themes" in your tamagui.config file`, fell back to no custom
 * config, and let `expo export` exit 0 having written no index.html.
 */
export const config = tamaguiConfig;

export type AppConfig = typeof tamaguiConfig;

declare module '@tamagui/core' {
  // eslint-disable-next-line @typescript-eslint/no-empty-object-type
  interface TamaguiCustomConfig extends AppConfig {}
}
