import type { ReactNode } from 'react';

import type { MascotLayer } from './compose';
import type { MascotRig, MascotStatus, MascotStyle } from './rig';

/** What one part draws, in the rig's 100 x 100 box; the part's group turns it about its pivot for the pose. */
export type MascotLayerArt = (args: { rig: MascotRig; layer: MascotLayer; status: MascotStatus }) => ReactNode;

// The seam for a second look of the same five: register its layer art under its style; pivots, poses and motion stay
// shared. The vector rig and the Blender set are built in and drawn by the Skia renderer itself.
const arts = new Map<MascotStyle, MascotLayerArt | 'built-in'>([
  ['vector', 'built-in'],
  ['rendered', 'built-in'],
]);

export function registerMascotArt(style: MascotStyle, art: MascotLayerArt): void {
  arts.set(style, art);
}

/** The styles that can be drawn in this build. */
export function availableMascotStyles(): MascotStyle[] {
  return [...arts.keys()];
}

/** The registered art for a style; null means the built-in vector rig. */
export function mascotArt(style: MascotStyle): MascotLayerArt | null {
  const art = arts.get(style);
  return art && art !== 'built-in' ? art : null;
}
