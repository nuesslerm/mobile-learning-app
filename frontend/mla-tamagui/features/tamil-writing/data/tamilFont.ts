import { isLoaded, loadAsync } from 'expo-font';

import notoSansTamil from '../../../assets/fonts/NotoSansTamil-Regular.ttf';
import { TAMIL_FONT_FAMILY, type TamilFontPort } from '../domain/font';

export const bundledTamilFont: TamilFontPort = {
  loaded: () => isLoaded(TAMIL_FONT_FAMILY),
  load: () => loadAsync({ [TAMIL_FONT_FAMILY]: notoSansTamil }),
};
