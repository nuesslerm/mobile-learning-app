import type { SkinColors, SkinCompactColors, SkinTabColors, SkinTheme } from '@lib/skin';
import { useAppearancePreference, useHydratedColorScheme } from '@lib/skin';

const syntaxLight = { comment: '#6a737d', keyword: '#d73a49', string: '#032f62', number: '#005cc5', type: '#e36209', function: '#6f42c1', variable: '#e36209', meta: '#005cc5', tag: '#22863a' };
const syntaxDark = { comment: '#8b949e', keyword: '#ff7b72', string: '#a5d6ff', number: '#79c0ff', type: '#ffa657', function: '#d2a8ff', variable: '#ffa657', meta: '#79c0ff', tag: '#7ee787' };

const light: SkinColors = {
  bgBase: '#ffffff',
  bgPanel: '#fafafa',
  bgGroup: '#ffffff',
  bgRaised: '#f4f4f5',
  borderSubtle: '#e4e4e7',
  textPrimary: '#09090b',
  textSecondary: '#52525b',
  textMuted: '#71717a',
  surfaceBright: '#18181b',
  accentBlue: '#18181b',
  onAccent: '#fafafa',
  statusGreen: '#16a34a',
  statusAmber: '#ca8a04',
  statusRed: '#dc2626',
  translucentFill: 'rgba(24,24,27,0.06)',
  chatForegroundStrong: '#09090b',
  sheetSurface: '#ffffff',
  userBorder: 'rgba(24,24,27,0.08)',
  composerSurface: '#ffffff',
  composerBorder: '#e4e4e7',
  inkOnFill: '#fafafa',
  fillStrong: 'rgba(24,24,27,0.12)',
  inkFaint: '#a1a1aa',
  dangerText: '#b91c1c',
  dangerSurface: 'rgba(220,38,38,0.08)',
  warningText: '#a16207',
  accentStrong: '#18181b',
  syntax: syntaxLight,
};

const dark: SkinColors = {
  bgBase: '#09090b',
  bgPanel: '#18181b',
  bgGroup: '#09090b',
  bgRaised: '#27272a',
  borderSubtle: '#27272a',
  textPrimary: '#fafafa',
  textSecondary: '#a1a1aa',
  textMuted: '#a1a1aa',
  surfaceBright: '#fafafa',
  accentBlue: '#fafafa',
  onAccent: '#18181b',
  statusGreen: '#4ade80',
  statusAmber: '#facc15',
  statusRed: '#f87171',
  translucentFill: 'rgba(250,250,250,0.08)',
  chatForegroundStrong: '#fafafa',
  sheetSurface: '#09090b',
  userBorder: 'rgba(250,250,250,0.08)',
  composerSurface: '#18181b',
  composerBorder: '#27272a',
  inkOnFill: '#18181b',
  fillStrong: 'rgba(250,250,250,0.16)',
  inkFaint: '#71717a',
  dangerText: '#fca5a5',
  dangerSurface: 'rgba(248,113,113,0.14)',
  warningText: '#fde047',
  accentStrong: '#fafafa',
  syntax: syntaxDark,
};

export const shadcnPalettes = { light, dark } as const;

export const shadcnRadii = { mark: 4, tile: 6, control: 8, surface: 10, floating: 14, pill: 999 } as const;
export const shadcnSpacing = { xs: 4, sm: 8, md: 12, lg: 16, xl: 24 } as const;

const tabsLight: SkinTabColors = { bg: '#ffffff', surface: '#fafafa', ink: '#09090b', muted: '#71717a', border: '#e4e4e7', headerInk: '#09090b', focus: '#18181b', danger: '#dc2626', recording: '#dc2626', scrim: 'rgba(0,0,0,0.4)', terminal: { background: '#ffffff', foreground: '#09090b', cursor: '#18181b' } };
const tabsDark: SkinTabColors = { bg: '#09090b', surface: '#18181b', ink: '#fafafa', muted: '#a1a1aa', border: '#27272a', headerInk: '#fafafa', focus: '#fafafa', danger: '#f87171', recording: '#f87171', scrim: 'rgba(0,0,0,0.6)', terminal: { background: '#09090b', foreground: '#fafafa', cursor: '#fafafa' } };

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
export function useShadcnScheme(): 'light' | 'dark' {
  const { preference } = useAppearancePreference();
  const system = useHydratedColorScheme();
  if (preference === 'light') return 'light';
  if (preference === 'dark') return 'dark';
  return system === 'light' ? 'light' : 'dark';
}

export function shadcnThemeFor(scheme: 'light' | 'dark'): SkinTheme {
  const colors = shadcnPalettes[scheme];
  return {
    scheme,
    appearanceName: 'shadcn',
    colors,
    tabs: scheme === 'dark' ? tabsDark : tabsLight,
    compact: compactOf(colors),
  };
}
