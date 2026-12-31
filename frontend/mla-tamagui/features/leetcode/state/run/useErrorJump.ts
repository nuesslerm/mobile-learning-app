import React from 'react';

import { createErrorJump, type ErrorJump } from '../../domain/run/errorJump';
import type { RunEditor } from '../../domain/run/runEditor';

export function useErrorJump(editorRef: React.RefObject<RunEditor | null>): ErrorJump {
  const ref = React.useRef<ErrorJump | null>(null);
  ref.current ??= createErrorJump(() => editorRef.current);
  return ref.current;
}
