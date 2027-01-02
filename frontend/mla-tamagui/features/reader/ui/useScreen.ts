import { useLifetime } from '@lib/effects';
import { Logger } from '@lib/logging';
import { useState } from 'react';
import { Platform, useWindowDimensions } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import * as ScreenOrientation from 'expo-screen-orientation';

/** iOS reports matching landscape insets on both sides, even though only one has a cutout. */
export function useScreen() {
  const insets = useSafeAreaInsets();
  const { width, height, fontScale } = useWindowDimensions();
  const [orientation, setOrientation] = useState(ScreenOrientation.Orientation.UNKNOWN);
  useLifetime(() => {
    if (Platform.OS !== 'ios') return;
    let pending = true;
    const subscription = ScreenOrientation.addOrientationChangeListener(({ orientationInfo }) => {
      pending = false;
      setOrientation(orientationInfo.orientation);
    });
    void ScreenOrientation.getOrientationAsync().then((value) => {
      if (pending) setOrientation(value);
    }).catch((error) => Logger.warn('reader_orientation_unavailable', { error: String(error) }));
    return () => {
      pending = false;
      subscription.remove();
    };
  });
  const rightCutout = orientation === ScreenOrientation.Orientation.LANDSCAPE_LEFT;
  const leftCutout = Platform.OS === 'ios' && !rightCutout;
  return {
    width: width || 844,
    height: height || 390,
    fontScale: fontScale || 1,
    left: rightCutout ? 14 : Math.max(14, insets.left),
    right: leftCutout ? 8 : Math.max(8, insets.right),
    bottom: Math.max(22, insets.bottom),
  };
}
