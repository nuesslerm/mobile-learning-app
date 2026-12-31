import { Logger } from '@lib/logging';
import { create } from 'zustand';

import { DEFAULT_PALETTE_ID, type CodePaletteId } from '../../domain/editor/palettes';

type CodeEditorSettingsState = {
  paletteId: CodePaletteId;
  setPalette: (id: CodePaletteId) => void;
};
export const useCodeEditorSettingsStore = create<CodeEditorSettingsState>(
  (set) => ({
    paletteId: DEFAULT_PALETTE_ID,
    setPalette: (id) => {
      Logger.info('editor.palette.set', {
        paletteId: id,
      });
      set({
        paletteId: id,
      });
    },
  })
);
