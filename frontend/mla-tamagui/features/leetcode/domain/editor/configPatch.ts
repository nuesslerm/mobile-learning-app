import { isLanguage, type CompletionConfig, type ConfigPatch, type EditorConfig } from '@lib/code-editor-api';

import type { EditorConfig as LegacyEditorConfig } from '../ports';

export type { LegacyEditorConfig };
export type LegacyConfigPatch = Partial<LegacyEditorConfig>;

const MAPPED = new Set(['language', 'wordWrap', 'showWhitespace', 'isDark', 'cursorColor', 'selectionColor', 'backgroundColor', 'gutterColor', 'borderColor', 'syntaxPalette', 'fontSize', 'lineHeight', 'tabSize']);

type Defined<T> = { [K in keyof T]?: Exclude<T[K], undefined> };

/** Only the values that are set: a patch must not carry a key it leaves alone. */
function defined<T extends object>(values: T): Defined<T> {
  return Object.fromEntries(Object.entries(values).filter(([, value]) => value !== undefined)) as Defined<T>;
}

/** The typed-API form of an old patch, or null when it holds a key the typed API does not carry (`initialText`, a language it does not name, anything unknown). */
export function toConfigPatch(legacy: LegacyConfigPatch): ConfigPatch | null {
  if (Object.keys(legacy).some((key) => !MAPPED.has(key))) return null;
  const { language } = legacy;
  if (language !== undefined && !isLanguage(language)) return null;
  const palette = defined({
    dark: legacy.isDark,
    cursor: legacy.cursorColor,
    selection: legacy.selectionColor,
    background: legacy.backgroundColor,
    gutter: legacy.gutterColor,
    border: legacy.borderColor,
    syntax: legacy.syntaxPalette,
  });
  return defined({
    language,
    wrap: legacy.wordWrap,
    whitespace: legacy.showWhitespace,
    tabSize: legacy.tabSize,
    fontSize: legacy.fontSize,
    lineHeight: legacy.lineHeight,
    palette: Object.keys(palette).length > 0 ? palette : undefined,
  });
}

/** The old form of a typed-API patch. */
export function toLegacyPatch(patch: ConfigPatch): LegacyConfigPatch {
  const palette = patch.palette ?? {};
  return defined({
    language: patch.language,
    wordWrap: patch.wrap,
    showWhitespace: patch.whitespace,
    tabSize: patch.tabSize,
    fontSize: patch.fontSize,
    lineHeight: patch.lineHeight,
    isDark: palette.dark,
    cursorColor: palette.cursor,
    selectionColor: palette.selection,
    backgroundColor: palette.background,
    gutterColor: palette.gutter,
    borderColor: palette.border,
    syntaxPalette: palette.syntax,
  });
}

export function toEditorConfig(legacy: LegacyEditorConfig, completion?: CompletionConfig): EditorConfig {
  return {
    language: isLanguage(legacy.language) ? legacy.language : 'python',
    wrap: legacy.wordWrap,
    whitespace: legacy.showWhitespace ?? false,
    tabSize: legacy.tabSize,
    fontSize: legacy.fontSize,
    lineHeight: legacy.lineHeight,
    palette: { dark: legacy.isDark, cursor: legacy.cursorColor, selection: legacy.selectionColor, background: legacy.backgroundColor, gutter: legacy.gutterColor, border: legacy.borderColor, ...(legacy.syntaxPalette === undefined ? {} : { syntax: legacy.syntaxPalette }) },
    ...(completion ? { completion } : {}),
  };
}
