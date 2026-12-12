export type { MascotStyle, MascotEyes, MascotLimb, MascotMouth, MascotPart, MascotPose, MascotRig, MascotStatus, Point } from './rig';
export { MASCOT_STYLES, MASCOT_POSES, POSES, STATUS_COLORS, limbRotation, statusOfPose } from './rig';
export { DEFAULT_MASCOT, MASCOTS, isMascotId, mascotRig, type MascotId } from './rigs';
export { composeMascot, handPoint, shapePath, type MascotLayer } from './compose';
export { MascotFigure, MascotStrip, preloadMascotRenderer } from './figure';
export type { MascotDrawingProps, MascotFigureProps, MascotMotion, MascotPartSlot, MascotStripProps, MascotTransform, RenderMascotPart } from './MascotCanvas';
export { availableMascotStyles, registerMascotArt, type MascotLayerArt } from './arts';
export {
  DEFAULT_CHOICE,
  MASCOT_CHOICE_KEY,
  formatMascotChoice,
  parseMascotChoice,
  type MascotChoice,
  configureMascotStorage,
  getMascotChoice,
  memoryMascotStorage,
  resetMascotChoice,
  setMascotChoice,
  useMascotChoice,
  type MascotChoiceStorage,
} from './mascotChoice';
