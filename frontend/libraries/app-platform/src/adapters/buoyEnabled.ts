import { Platform } from 'react-native';

import { isBuoyEnabled } from './buoyPolicy';

export const buoyEnabled = isBuoyEnabled({
  os: Platform.OS,
  deviceLab: process.env.EXPO_PUBLIC_DEVICE_LAB,
  dev: __DEV__,
  appEnv: process.env.EXPO_PUBLIC_APP_ENV,
  optOut: process.env.EXPO_PUBLIC_BUOY,
});
