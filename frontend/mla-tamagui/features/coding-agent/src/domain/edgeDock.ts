import type { DockPose } from './dockMood';
import type { DockStatus } from './dockStatus';

export type DockSide = 'left' | 'right' | 'bottom';

/** Where the mascot rests: an edge and how far along it, 0 at the top (or, on the bottom edge, the left) and 1 at the other end. */
export interface DockPlacement {
  side: DockSide;
  at: number;
}

export const DEFAULT_PLACEMENT: DockPlacement = { side: 'right', at: 0.3 };

/** The mascot's box in points; it rests with this share of it on screen. */
export const MASCOT_SIZE = 60;
export const VISIBLE_SHARE = 0.64;
/** On the bottom edge more shows, so the face clears the edge while the hands rest on it. */
export const BOTTOM_VISIBLE_SHARE = 0.7;
/** Kept clear above the band, so the mascot never sits on the header and its title. */
export const HEADER_CLEARANCE = 76;
const FOOTER_CLEARANCE = 96;
/** Kept clear of the rounded corners when the mascot rests on the bottom edge. */
const CORNER_CLEARANCE = 28;

export interface DockBand {
  top: number;
  bottom: number;
}

export function dockBand(height: number, insetTop: number, insetBottom: number): DockBand {
  const top = insetTop + HEADER_CLEARANCE;
  return { top, bottom: Math.max(top, height - insetBottom - FOOTER_CLEARANCE - MASCOT_SIZE) };
}

const clamp01 = (value: number) => {
  'worklet';
  return Math.min(1, Math.max(0, value));
};

export interface Screen {
  width: number;
  height: number;
}

const along = (side: DockSide, screen: Screen, band: DockBand) => {
  'worklet';
  return side === 'bottom' ? { from: CORNER_CLEARANCE, to: screen.width - CORNER_CLEARANCE - MASCOT_SIZE } : { from: band.top, to: band.bottom };
};

/** The top-left of the mascot's box when it rests at `placement`: half out of view past its edge. */
export function restPoint(placement: DockPlacement, screen: Screen, band: DockBand): { x: number; y: number } {
  'worklet';
  const { from, to } = along(placement.side, screen, band);
  const run = from + clamp01(placement.at) * (to - from);
  const hidden = MASCOT_SIZE * (1 - VISIBLE_SHARE);
  if (placement.side === 'bottom') return { x: run, y: screen.height - MASCOT_SIZE * BOTTOM_VISIBLE_SHARE };
  return { x: placement.side === 'right' ? screen.width - MASCOT_SIZE + hidden : -hidden, y: run };
}

/** The placement on `side` nearest to a box dropped at (x, y). */
export function placementAt(side: DockSide, x: number, y: number, screen: Screen, band: DockBand): DockPlacement {
  'worklet';
  const { from, to } = along(side, screen, band);
  const span = to - from;
  return { side, at: span > 0 ? clamp01(((side === 'bottom' ? x : y) - from) / span) : 0 };
}

/** The edge a finger let go at is closest to; the top is never one, it belongs to the header. */
export function nearestEdge(x: number, y: number, screen: Screen): DockSide {
  'worklet';
  const toSide = Math.min(x, screen.width - x);
  if (screen.height - y < toSide) return 'bottom';
  return x < screen.width / 2 ? 'left' : 'right';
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
  if ((side !== 'left' && side !== 'right' && side !== 'bottom') || typeof at !== 'number' || !Number.isFinite(at)) return null;
  return { side, at: clamp01(at) };
}

/** What VoiceOver reads for the mascot: the action, then the status. */
export function mascotLabel(status: DockStatus, open: boolean): string {
  const action = open ? 'Close the agent' : 'Open the agent';
  if (status.kind === 'needs-you') return `${action}. Needs you: ${status.title}`;
  if (status.kind === 'working') return `${action}. ${status.count > 1 ? `${status.count} running` : `Working on ${status.title}`}`;
  return `${action}. Agent idle`;
}

/** Where a drag is: held by the hand, flying to an edge after the release, or at rest there. */
export type DockPhase = 'lifted' | 'landing' | 'resting';

/** The figure's pose: a held mascot dangles, a released one lands arms out, and an idle one holds the frame with one arm and waves the other. */
export function edgePose(pose: DockPose, side: DockSide, phase: DockPhase): DockPose | 'dangling' | 'landing' | 'peeking' | 'leaning' {
  if (phase === 'lifted') return 'dangling';
  if (phase === 'landing') return 'landing';
  if (pose !== 'docked') return pose;
  return side === 'bottom' ? 'peeking' : 'leaning';
}
