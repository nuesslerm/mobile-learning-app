import { Logger } from '@lib/logging';
import { LoadSkiaWeb } from '@shopify/react-native-skia/lib/module/web';
import { useSyncExternalStore } from 'react';
import { View } from 'react-native';

import type { MascotFigureProps, MascotStripProps } from './MascotCanvas';

type Renderer = typeof import('./MascotCanvas');

// The same CanvasKit build the Tamil pad loads. Skia binds CanvasKit when its module first runs, so the renderer is
// imported only after the load, never with the app.
const SKIA_WASM_BASE = 'https://cdn.jsdelivr.net/npm/canvaskit-wasm@0.41.0/bin/full';

let renderer: Renderer | null = null;
let loading: Promise<void> | null = null;
const listeners = new Set<() => void>();

function load() {
  loading ??= LoadSkiaWeb({ locateFile: (file) => `${SKIA_WASM_BASE}/${file}` })
    .then(() => import('./MascotCanvas'))
    .then((module) => {
      renderer = module;
      listeners.forEach((listener) => listener());
    })
    .catch((cause: unknown) => Logger.withError(cause).warn('skin.mascot.canvaskit_load_failed'));
  return loading;
}

/** Loads CanvasKit and the renderer now rather than on the first figure; resolves when figures can draw. */
export const preloadMascotRenderer = (): Promise<void> => load();

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  if (!renderer) void load();
  return () => void listeners.delete(listener);
};

/** Until CanvasKit lands, and in the static render, a mascot holds its place empty. */
function useRenderer(): Renderer | null {
  return useSyncExternalStore(subscribe, () => renderer, () => null);
}

// Skia's web canvas drops a testID, so the box around it carries the name.
export function MascotFigure({ testID, ...props }: MascotFigureProps) {
  const loaded = useRenderer();
  const side = props.size + (props.pad ?? 0) * 2;
  return (
    <View pointerEvents="none" style={{ width: side, height: side }} testID={testID}>
      {loaded ? <loaded.MascotFigure {...props} /> : null}
    </View>
  );
}

export function MascotStrip({ testID, ...props }: MascotStripProps) {
  const loaded = useRenderer();
  const width = props.poses.length * props.size + (props.poses.length - 1) * props.gap;
  return (
    <View pointerEvents="none" style={{ width, height: props.size }} testID={testID}>
      {loaded ? <loaded.MascotStrip {...props} /> : null}
    </View>
  );
}
