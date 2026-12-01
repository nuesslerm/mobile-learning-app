import { Platform } from 'react-native';

// react-native-web's Text takes `selectable`, but the design system's Text renders a plain DOM node on web
export const SELECTABLE = Platform.OS === 'web' ? { userSelect: 'text' as const } : { selectable: true };
