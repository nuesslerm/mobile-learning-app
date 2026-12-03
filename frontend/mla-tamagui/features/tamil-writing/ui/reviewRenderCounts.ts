type ReviewComponent = 'TamilReviewScreen' | 'TracingCanvas';
type RenderListener = (name: ReviewComponent) => void;

const listeners = new Set<RenderListener>();

export function subscribeReviewRenders(listener: RenderListener) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

export function recordReviewRender(name: ReviewComponent) {
  for (const listener of listeners) listener(name);
}
