import { Logger } from '@lib/logging';
import React from 'react';
import type { TextInput } from 'react-native';

import type { Selection } from '../../domain/editor/types';
import type { EditorLanguage } from '../editor-header/editorLanguageMenu';
import { iosCanvas } from './canvasPlatform';

/** The native input that takes typing until the editor page is up. It owns its buffer until blur. */
export function useStartupInput() {
  const input = React.useRef<React.ComponentRef<typeof TextInput>>(null);
  const language = React.useRef<EditorLanguage | null>(null);
  const selection = React.useRef<Selection>({ start: 0, end: 0 });
  const height = React.useRef(0);
  const mountedAt = React.useRef(Date.now());
  const wasShown = React.useRef(iosCanvas);
  const [focused, setFocused] = React.useState(false);
  const track = React.useCallback((ready: boolean, nowFocused: boolean) => {
    if (iosCanvas && (!ready || nowFocused)) wasShown.current = true;
    else if (wasShown.current) {
      wasShown.current = false;
      Logger.info('editor.startup_overlay.hidden', { sinceScreenMountMs: Date.now() - mountedAt.current });
    }
  }, []);
  const changeFocus = React.useCallback((ready: boolean, nowFocused: boolean) => {
    setFocused(nowFocused);
    track(ready, nowFocused);
  }, [track]);
  /** Drops what the input holds: the document behind it is about to be another one. */
  const abandon = React.useCallback((ready: boolean) => {
    language.current = null;
    input.current?.blur();
    changeFocus(ready, false);
  }, [changeFocus]);
  return { input, language, selection, height, focused, track, changeFocus, abandon };
}
export type StartupInput = ReturnType<typeof useStartupInput>;
