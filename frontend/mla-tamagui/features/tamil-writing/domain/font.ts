/**
 * The font remote-chat-agent draws its reference in when it marks a word. A
 * template printed in the platform's own Tamil font teaches a different shape
 * (ை in the browser's fallback reads as ெ there), and the marker rejects it.
 */
export const TAMIL_FONT_FAMILY = 'NotoSansTamil';

/** The bundled font of that family. */
export type TamilFontPort = {
  loaded(): boolean;
  load(): Promise<void>;
};
