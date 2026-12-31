import { useLifetime } from '@lib/effects';
import { useKeyboardStore } from '@lib/keyboard';
import React from 'react';
import { Platform } from 'react-native';

import type { ConsoleState } from '../../state/console/useConsole';
import type { EditorInputHandle } from '../editor/EditorInput';
import { nativeCanvas } from '../editor/canvasPlatform';

// Only Android's editor answers the blur sent as the console opens with a focus event; the web page and iOS do not.
const openFocusGraceMs = () => (Platform.OS === 'android' ? 1000 : 0);

type Input = Pick<ConsoleState, 'openConsole' | 'closeConsole'> & {
  editorRef: React.RefObject<EditorInputHandle | null>;
  keyboardVisible: boolean;
  dismissEditorKeyboard: () => void;
};

/** Takes the focus from the editor while the console is open and gives it back once the sheet is gone. */
export function useConsoleFocus({ editorRef, keyboardVisible, dismissEditorKeyboard, openConsole, closeConsole }: Input) {
  const editorFocused = React.useRef(false);
  const openedAt = React.useRef(0);
  const refocusAfter = React.useRef(false);
  const refocusWhenHidden = React.useRef(false);
  const refocusOnKeyboardHide = React.useRef(false);
  const open = React.useCallback(() => {
    refocusAfter.current = nativeCanvas && keyboardVisible && editorFocused.current;
    openedAt.current = Date.now();
    dismissEditorKeyboard();
    openConsole('testcase');
  }, [dismissEditorKeyboard, keyboardVisible, openConsole]);
  const closed = React.useCallback(() => {
    closeConsole('sheet');
    refocusWhenHidden.current = refocusAfter.current;
    refocusAfter.current = false;
  }, [closeConsole]);
  // Android keeps its keyboard up under the blurred editor and drops it as the sheet leaves, so the editor is focused only once the sheet is gone.
  // The page still counts the editor as focused (only the keyboard went), so a plain focus() is a no-op: let go first.
  const reclaim = React.useCallback(() => {
    editorRef.current?.blur();
    setTimeout(() => editorRef.current?.focus(), 80);
  }, [editorRef]);
  const hidden = React.useCallback(() => {
    if (!refocusWhenHidden.current) return;
    refocusWhenHidden.current = false;
    reclaim();
    // The keyboard's own drop can land after this focus and take it down with it: the first hide inside a second is answered once.
    refocusOnKeyboardHide.current = true;
    setTimeout(() => { refocusOnKeyboardHide.current = false; }, 1000);
  }, [reclaim]);
  useLifetime(() => useKeyboardStore.subscribe((state, previous) => {
    if (state.visible || !previous.visible || !refocusOnKeyboardHide.current) return;
    refocusOnKeyboardHide.current = false;
    reclaim();
  }));
  const editorFocusChanged = React.useCallback((focused: boolean) => {
    editorFocused.current = focused;
    // Android's editor answers our own blur with a focus event; only a later one is the person's tap.
    if (focused && Date.now() - openedAt.current > openFocusGraceMs()) closeConsole('editor-focus');
  }, [closeConsole]);
  return { open, closed, hidden, editorFocused, editorFocusChanged };
}
