import { Logger } from '@lib/logging';
import { useQuery } from '@tanstack/react-query';
import { isLoaded, loadAsync } from 'expo-font';

import notoSansTamil from '../../../assets/fonts/NotoSansTamil-Regular.ttf';

/**
 * The font remote-chat-agent draws its reference in when it marks a word. A
 * template printed in the platform's own Tamil font teaches a different shape
 * (ை in the browser's fallback reads as ெ there), and the marker rejects it.
 */
export const TAMIL_FONT_FAMILY = 'NotoSansTamil';

/** True once the bundled font is ready to draw with. */
export function useTamilFont(): boolean {
  return useQuery({
    queryKey: ['tamil-writing', 'font'],
    queryFn: async () => {
      try {
        await loadAsync({ [TAMIL_FONT_FAMILY]: notoSansTamil });
        return true;
      } catch (cause) {
        Logger.withError(cause).error('tamil.font.load_failed');
        throw cause;
      }
    },
    initialData: () => (isLoaded(TAMIL_FONT_FAMILY) ? true : undefined),
    staleTime: Infinity,
  }).isSuccess;
}
