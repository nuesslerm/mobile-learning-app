import { Platform } from 'react-native';

export const iosCanvas = Platform.OS === 'ios';
// The iOS editor look is the reference: Android takes it too, and only the web page keeps its own.
export const nativeCanvas = Platform.OS !== 'web';
