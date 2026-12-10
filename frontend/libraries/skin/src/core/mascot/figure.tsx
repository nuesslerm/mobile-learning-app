// On iOS and Android Skia is linked into the app, so the renderer is imported directly. Same extension as figure.web.tsx:
// Metro tries a plain .ts before a .web.tsx, so a .ts here would shadow the web fork.
export { MascotFigure, MascotStrip } from './MascotCanvas';

/** Skia is linked in on iOS and Android, so the renderer is ready at once. */
export const preloadMascotRenderer = (): Promise<void> => Promise.resolve();
