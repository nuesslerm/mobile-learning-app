export interface SkinSyntaxColors {
  comment: string;
  keyword: string;
  string: string;
  number: string;
  type: string;
  function: string;
  variable: string;
  meta: string;
  tag: string;
}

export interface SkinColors {
  bgBase: string;
  bgPanel: string;
  bgGroup: string;
  bgRaised: string;
  borderSubtle: string;
  textPrimary: string;
  textSecondary: string;
  textMuted: string;
  surfaceBright: string;
  accentBlue: string;
  onAccent: string;
  statusGreen: string;
  statusAmber: string;
  statusRed: string;
  translucentFill: string;
  chatForegroundStrong: string;
  sheetSurface: string;
  userBorder: string;
  composerSurface: string;
  composerBorder: string;
  /** Text or an icon on a filled accent or status surface. */
  inkOnFill: string;
  /** A fill one step stronger than `translucentFill`. */
  fillStrong: string;
  /** Ink fainter than `textMuted`, for a mark that should recede. */
  inkFaint: string;
  /** Text that reports a failure. */
  dangerText: string;
  /** The surface behind what reports a failure. */
  dangerSurface: string;
  /** Text that warns. */
  warningText: string;
  /** The accent one step stronger, for text on a plain surface. */
  accentStrong: string;
  syntax: SkinSyntaxColors;
}

/** What the terminal, browser and note tabs paint with. */
export interface SkinTabColors {
  bg: string;
  surface: string;
  ink: string;
  muted: string;
  border: string;
  headerInk: string;
  focus: string;
  danger: string;
  recording: string;
  scrim: string;
  terminal: { background: string; foreground: string; cursor: string };
}

/** What the compact screens (a course, a library, a writing pad) paint with. */
export interface SkinCompactColors {
  background: string;
  surface: string;
  raised: string;
  line: string;
  foreground: string;
  muted: string;
  green: string;
  gold: string;
  red: string;
}

/** The colors a skin paints with; screens read them instead of a skin's own palette. */
export interface SkinTheme {
  scheme: 'light' | 'dark';
  /** What the look in use is called, for the Settings row that leads to it. */
  appearanceName: string;
  colors: SkinColors;
  tabs: SkinTabColors;
  compact: SkinCompactColors;
}
