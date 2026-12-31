import { useThemeMode } from '@lib/skin/ui';
import { useColorScheme } from 'react-native';

import { nativeCanvas } from './canvasPlatform';
import { useEditorAppearance } from './useEditorAppearance';

/** The editor's colours, and whether the screen around it takes them: only where the app and the palette are both light or both dark. */
export function useCanvasLook() {
  const appearance = useEditorAppearance(nativeCanvas);
  const mode = useThemeMode();
  const systemScheme = useColorScheme() ?? 'light';
  const appScheme = mode === 'system' ? systemScheme : mode;
  const matches = nativeCanvas && appScheme === appearance.palette.appearance;
  const canvasBackground = matches ? appearance.backgroundColor : undefined;
  const darkCanvas = matches && appScheme === 'dark';
  return { appearance, appScheme, canvasBackground, darkCanvas, darkBackground: darkCanvas ? canvasBackground : undefined };
}
