import { useWindowDimensions } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

/** The landscape screen, and how far its floating controls stay from the edges. */
export function useScreen() {
  const insets = useSafeAreaInsets();
  const { width, height, fontScale } = useWindowDimensions();
  return {
    width: width || 844,
    height: height || 390,
    fontScale: fontScale || 1,
    left: Math.max(14, insets.left),
    right: Math.max(8, insets.right - insets.left),
    bottom: Math.max(22, insets.bottom),
  };
}
