type ChartInkName = 'primary' | 'accent' | 'success' | 'warning' | 'destructive' | 'muted';

type ChartTheme = Record<string, { val?: string } | undefined>;

// react-native-svg takes plain strings, so semantic names resolve through the theme here.
export function tokenValue(theme: ChartTheme, name: string): string {
  return theme[name]?.val ?? theme.transparent?.val ?? 'transparent';
}

// `accent` and `muted` name surfaces in the theme; a mark drawn on a surface takes their ink.
const MARK_TOKEN: Record<ChartInkName, string> = {
  primary: 'primary',
  accent: 'chart-accent',
  success: 'success',
  warning: 'warning',
  destructive: 'destructive',
  muted: 'muted-foreground',
};

export function markColor(theme: ChartTheme, color: ChartInkName | undefined): string {
  return tokenValue(theme, MARK_TOKEN[color ?? 'primary']);
}
