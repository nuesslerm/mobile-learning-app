import { makeMutable, useAnimatedReaction, type SharedValue } from 'react-native-reanimated';

/** How far the page has slid sideways, in points: the agent pill rides along with it. */
export const pillShift = makeMutable(0);

/** The page that slides (the drawer's content) reports its travel; the pill reads `pillShift`. */
export function useReportPageShift(progress: SharedValue<number>, distance: number) {
  useAnimatedReaction(
    () => progress.value * distance,
    (shift) => {
      pillShift.value = shift;
    },
    [distance],
  );
}
