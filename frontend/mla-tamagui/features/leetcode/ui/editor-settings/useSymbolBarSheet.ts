import { Logger } from '@lib/logging';
import React from 'react';

import type { EditorInputHandle } from '../editor/EditorInput';
import { iosCanvas } from '../editor/canvasPlatform';

type Input = {
  editorRef: React.RefObject<EditorInputHandle | null>;
  editorFocused: React.RefObject<boolean>;
  dismissEditorKeyboard: () => void;
  problemId: string | undefined;
};

/** Whether the Symbol Bar sheet is open; the editor gets its focus back when it had it before. */
export function useSymbolBarSheet({ editorRef, editorFocused, dismissEditorKeyboard, problemId }: Input) {
  const [open, setOpen] = React.useState(false);
  const refocus = React.useRef(false);
  const show = React.useCallback(() => {
    Logger.info('editor_v2.symbol_bar.open', { problemId });
    refocus.current = editorFocused.current;
    dismissEditorKeyboard();
    setOpen(true);
  }, [dismissEditorKeyboard, editorFocused, problemId]);
  const restore = React.useCallback(() => {
    if (!refocus.current) return;
    refocus.current = false;
    editorRef.current?.focus();
  }, [editorRef]);
  const onOpenChange = React.useCallback((next: boolean) => {
    setOpen(next);
    if (!next && !iosCanvas) restore();
  }, [restore]);
  return { open, show, onOpenChange, onDismiss: restore };
}
