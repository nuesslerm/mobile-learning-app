import type { SkinColors, SkinCompactColors, SkinTabColors, SkinTheme } from '@lib/skin';
import { useAppearancePreference, useHydratedColorScheme } from '@lib/skin';

const syntaxLight = { comment: '#6a737d', keyword: '#d73a49', string: '#032f62', number: '#005cc5', type: '#e36209', function: '#6f42c1', variable: '#e36209', meta: '#005cc5', tag: '#22863a' };
const syntaxDark = { comment: '#8b949e', keyword: '#ff7b72', string: '#a5d6ff', number: '#79c0ff', type: '#ffa657', function: '#d2a8ff', variable: '#ffa657', meta: '#79c0ff', tag: '#7ee787' };

const light: SkinColors = {
  bgBase: '#ffffff',
  bgPanel: '#f2f2f7',
  bgGroup: '#ffffff',
  bgRaised: '#e5e5ea',
  borderSubtle: '#d1d1d6',
  textPrimary: '#000000',
  textSecondary: '#3c3c43',
  textMuted: '#6c6c70',
  surfaceBright: '#1c1c1e',
  accentBlue: '#007aff',
  onAccent: '#ffffff',
  statusGreen: '#248a3d',
  statusAmber: '#b25000',
  statusRed: '#d70015',
  translucentFill: 'rgba(120,120,128,0.16)',
  chatForegroundStrong: '#000000',
  sheetSurface: '#f2f2f7',
  userBorder: 'rgba(0,0,0,0.08)',
  composerSurface: '#ffffff',
  composerBorder: 'rgba(0,0,0,0.12)',
  inkOnFill: '#ffffff',
  fillStrong: 'rgba(120,120,128,0.24)',
  inkFaint: '#8e8e93',
  dangerText: '#d70015',
  dangerSurface: 'rgba(255,59,48,0.1)',
  warningText: '#b25000',
  accentStrong: '#0040dd',
  syntax: syntaxLight,
};

const dark: SkinColors = {
  bgBase: '#000000',
  bgPanel: '#1c1c1e',
  bgGroup: '#1c1c1e',
  bgRaised: '#2c2c2e',
  borderSubtle: '#38383a',
  textPrimary: '#ffffff',
  textSecondary: '#ebebf5',
  textMuted: '#98989f',
  surfaceBright: '#e5e5ea',
  accentBlue: '#0a84ff',
  onAccent: '#ffffff',
  statusGreen: '#30d158',
  statusAmber: '#ffd60a',
  statusRed: '#ff453a',
  translucentFill: 'rgba(120,120,128,0.36)',
  chatForegroundStrong: '#ffffff',
  sheetSurface: '#1c1c1e',
  userBorder: 'rgba(255,255,255,0.08)',
  composerSurface: '#1c1c1e',
  composerBorder: 'rgba(255,255,255,0.12)',
  inkOnFill: '#000000',
  fillStrong: 'rgba(120,120,128,0.48)',
  inkFaint: '#636366',
  dangerText: '#ff6961',
  dangerSurface: 'rgba(255,69,58,0.16)',
  warningText: '#ffd60a',
  accentStrong: '#64a8ff',
  syntax: syntaxDark,
};

export const rnPalettes = { light, dark } as const;

export const rnRadii = { mark: 4, tile: 10, control: 12, surface: 16, floating: 24, pill: 999 } as const;
export const rnSpacing = { xs: 4, sm: 8, md: 12, lg: 16, xl: 24 } as const;

const tabsLight: SkinTabColors = { bg: '#ffffff', surface: '#f2f2f7', ink: '#000000', muted: '#6c6c70', border: '#d1d1d6', headerInk: '#000000', focus: '#007aff', danger: '#d70015', recording: '#ff3b30', scrim: 'rgba(0,0,0,0.4)', terminal: { background: '#ffffff', foreground: '#000000', cursor: '#007aff' } };
const tabsDark: SkinTabColors = { bg: '#000000', surface: '#1c1c1e', ink: '#ffffff', muted: '#98989f', border: '#38383a', headerInk: '#ffffff', focus: '#0a84ff', danger: '#ff453a', recording: '#ff453a', scrim: 'rgba(0,0,0,0.6)', terminal: { background: '#000000', foreground: '#ffffff', cursor: '#0a84ff' } };

function compactOf(colors: SkinColors): SkinCompactColors {
  return {
    background: colors.bgBase,
    surface: colors.bgPanel,
    raised: colors.bgRaised,
    line: colors.borderSubtle,
    foreground: colors.textPrimary,
    muted: colors.textMuted,
    green: colors.statusGreen,
    gold: colors.statusAmber,
    red: colors.statusRed,
  };
}

/** Dark unless the person asked for light, or for the device's setting and the device is light. */
export function useRnScheme(): 'light' | 'dark' {
  const { preference } = useAppearancePreference();
  const system = useHydratedColorScheme();
  if (preference === 'light') return 'light';
  if (preference === 'dark') return 'dark';
  return system === 'light' ? 'light' : 'dark';
}

export function rnThemeFor(scheme: 'light' | 'dark'): SkinTheme {
  const colors = rnPalettes[scheme];
  return {
    scheme,
    appearanceName: 'React Native',
    colors,
    tabs: scheme === 'dark' ? tabsDark : tabsLight,
    compact: compactOf(colors),
  };
}
