import { Logger } from '@lib/logging';
import { LoadSkiaWeb, WithSkiaWeb } from '@shopify/react-native-skia/lib/module/web';

export { LoadSkiaWeb, WithSkiaWeb };

const CANVASKIT_BASE = 'https://cdn.jsdelivr.net/npm/canvaskit-wasm@0.41.0/bin/full';

export async function prepareChartCanvas(): Promise<boolean> {
  if (typeof window === 'undefined') return false;
  try {
    await LoadSkiaWeb({ locateFile: (file) => `${CANVASKIT_BASE}/${file}` });
    return true;
  } catch (error) {
    Logger.withError(error).warn('ds.chart.canvaskit_load_failed');
    return false;
  }
}
