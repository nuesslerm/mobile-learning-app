import { useSyncExternalStore } from 'react';

import { recordReviewRender } from './reviewRenderCounts';
import { TracingCanvasSkia } from './TracingCanvasSkia';
import { TracingCanvasSvg } from './TracingCanvasSvg';
import type { TracingCanvasProps } from './useTracingPad';

const Renderer = process.env.EXPO_PUBLIC_TAMIL_CANVAS === 'skia' ? TracingCanvasSkia : TracingCanvasSvg;
const subscribeNever = () => () => undefined;

export function TracingCanvas(props: TracingCanvasProps) {
  if (process.env.NODE_ENV === 'test') recordReviewRender('TracingCanvas');
  // Repaint the exported canvas once so its inline colors use the reader’s appearance.
  const hydrated = useSyncExternalStore(subscribeNever, () => true, () => false);
  return <Renderer key={String(hydrated)} {...props} />;
}
