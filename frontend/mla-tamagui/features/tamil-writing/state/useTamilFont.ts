import { Logger } from '@lib/logging';
import { useQuery } from '@tanstack/react-query';

import { useTamilWriting } from './useCases';

/** True once the bundled font is ready to draw with. */
export function useTamilFont(): boolean {
  const run = useTamilWriting();
  return useQuery({
    queryKey: ['tamil-writing', 'font'],
    queryFn: async () => {
      try {
        await run({ kind: 'LoadTamilFont' });
        return true;
      } catch (cause) {
        Logger.withError(cause).error('tamil.font.load_failed');
        throw cause;
      }
    },
    staleTime: Infinity,
  }).isSuccess;
}
