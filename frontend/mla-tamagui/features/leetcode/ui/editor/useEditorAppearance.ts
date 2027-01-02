import type { EditorConfig } from '../../domain/ports';
import { useCodeEditorSettingsStore } from '../../state/editor/editorSettings';
import { type CodePaletteId, DEFAULT_PALETTE_ID, getPalette } from '../../domain/editor/palettes';

export function useEditorAppearance(canvas: boolean) {
  const paletteId = useCodeEditorSettingsStore((state) => state.paletteId);
  return editorAppearanceFor(paletteId, canvas);
}

export function editorAppearanceFor(paletteId: CodePaletteId, canvas: boolean) {
  const palette = getPalette(paletteId);
  const contrast = canvas && paletteId === DEFAULT_PALETTE_ID;

  const syntaxPalette: EditorConfig['syntaxPalette'] = canvas ? (contrast ? 'contrast' : 'default') : undefined;

  return {
    palette,
    paletteId,
    backgroundColor: contrast ? '#000000' : palette.background,
    syntaxPalette,
    isDark: palette.appearance === 'dark',
  };
}
