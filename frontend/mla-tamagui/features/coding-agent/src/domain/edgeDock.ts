import type { DockStatus } from './dockStatus';

export type DockSide = 'left' | 'right';

/** Where the mascot rests: an edge and how far down the free band it sits, 0 at the top, 1 at the bottom. */
export interface DockPlacement {
  side: DockSide;
  at: number;
}

export const DEFAULT_PLACEMENT: DockPlacement = { side: 'right', at: 0.3 };

/** The mascot's box in points; it rests with this share of it on screen. */
export const MASCOT_SIZE = 60;
export const VISIBLE_SHARE = 0.58;
/** Kept clear above the band, so the mascot never sits on the header and its title. */
export const HEADER_CLEARANCE = 76;
const FOOTER_CLEARANCE = 96;

export interface DockBand {
  top: number;
  bottom: number;
}

export function dockBand(height: number, insetTop: number, insetBottom: number): DockBand {
  const top = insetTop + HEADER_CLEARANCE;
  return { top, bottom: Math.max(top, height - insetBottom - FOOTER_CLEARANCE - MASCOT_SIZE) };
}

const clamp01 = (value: number) => Math.min(1, Math.max(0, value));

export function placementY(placement: DockPlacement, band: DockBand): number {
  return band.top + clamp01(placement.at) * (band.bottom - band.top);
}

export function placementFrom(side: DockSide, y: number, band: DockBand): DockPlacement {
  const span = band.bottom - band.top;
  return { side, at: span > 0 ? clamp01((y - band.top) / span) : 0 };
}

/** The x of the mascot's box when it rests on `side`. */
export function dockedX(side: DockSide, width: number): number {
  'worklet';
  return side === 'right' ? width - MASCOT_SIZE * VISIBLE_SHARE : -MASCOT_SIZE * (1 - VISIBLE_SHARE);
}

export function nearestSide(x: number, width: number): DockSide {
  'worklet';
  return x < width / 2 ? 'left' : 'right';
}

/** How far the hanging body swings from the drag's sideways speed, in degrees: it trails the finger. */
export function swingFor(velocityX: number): number {
  'worklet';
  return Math.max(-55, Math.min(55, velocityX * 0.045));
}

/** A stored placement, or null when the value is not one. */
export function placementOf(value: unknown): DockPlacement | null {
  if (!value || typeof value !== 'object') return null;
  const { side, at } = value as Record<string, unknown>;
  if ((side !== 'left' && side !== 'right') || typeof at !== 'number' || !Number.isFinite(at)) return null;
  return { side, at: clamp01(at) };
}

/** What VoiceOver reads for the mascot: the action, then the status. */
export function mascotLabel(status: DockStatus, open: boolean): string {
  const action = open ? 'Close the agent' : 'Open the agent';
  if (status.kind === 'needs-you') return `${action}. Needs you: ${status.title}`;
  if (status.kind === 'working') return `${action}. ${status.count > 1 ? `${status.count} running` : `Working on ${status.title}`}`;
  return `${action}. Agent idle`;
}
