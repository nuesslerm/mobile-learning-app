import { useCallback, useRef, useState } from 'react';
import { Platform } from 'react-native';

import type { WorkspaceActionsProps } from '../ports/HostWorkspaceList';

/** Renaming a workspace from its actions, whatever the sheet looks like: the page, the draft, and a save that waits for the one before it. */
export function useWorkspaceRename({ name, saving, onRename }: Pick<WorkspaceActionsProps, 'name' | 'saving' | 'onRename'>) {
  const [renaming, setRenaming] = useState(false);
  const [draft, setDraft] = useState(name);
  return {
    renaming,
    start: () => setRenaming(true),
    draft,
    setDraft,
    save: () => {
      if (!saving) onRename(draft.trim());
    },
  };
}

/**
 * A touch held on a row opens a sheet under the finger, and on the web its release would press whatever control just mounted there. The
 * returned setter takes the sheet's element: inside it a click counts only on the control the press began on. Nothing to set off the web.
 */
export function useHeldTouchGuard(): ((element: unknown) => void) | undefined {
  const detach = useRef<(() => void) | undefined>(undefined);
  const pressed = useRef<Element | null>(null);
  const setPanel = useCallback((panel: unknown) => {
    detach.current?.();
    detach.current = undefined;
    if (Platform.OS !== 'web' || !(panel instanceof HTMLElement)) return;
    const control = (event: Event) => (event.target instanceof Element ? event.target.closest('[role="button"], [role="radio"], button, input') : null);
    const down = (event: PointerEvent) => {
      pressed.current = control(event);
    };
    const cancel = () => {
      pressed.current = null;
    };
    const click = (event: MouseEvent) => {
      if (event.detail > 0 && (!pressed.current || pressed.current !== control(event))) {
        event.preventDefault();
        event.stopPropagation();
      }
      pressed.current = null;
    };
    panel.addEventListener('pointerdown', down, true);
    panel.addEventListener('pointercancel', cancel, true);
    panel.addEventListener('click', click, true);
    detach.current = () => {
      panel.removeEventListener('pointerdown', down, true);
      panel.removeEventListener('pointercancel', cancel, true);
      panel.removeEventListener('click', click, true);
    };
  }, []);
  return Platform.OS === 'web' ? setPanel : undefined;
}
