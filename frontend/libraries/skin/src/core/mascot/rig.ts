/** What the mascot is doing; the dock picks one, the showcase draws all of them. */
export type MascotPose = 'docked' | 'waving' | 'dangling' | 'needs-you' | 'working' | 'idle' | 'celebrating' | 'thinking' | 'sleepy' | 'oops' | 'peeking' | 'landing' | 'leaning';
export const MASCOT_POSES: readonly MascotPose[] = ['docked', 'waving', 'dangling', 'needs-you', 'working', 'idle', 'celebrating', 'thinking', 'sleepy', 'oops', 'peeking', 'landing', 'leaning'];

/** How a mascot is drawn: the vector rig, or image layers rendered offline over the same pivots. */
export type MascotStyle = 'vector' | 'rendered';
export const MASCOT_STYLES: readonly MascotStyle[] = ['vector', 'rendered'];

/** The agent's state as the mascot shows it: a badge, a glow or a coloured bulb. */
export type MascotStatus = 'idle' | 'working' | 'needs-you';

export type MascotEyes = 'open' | 'happy' | 'wide' | 'focus' | 'sleepy';
export type MascotMouth = 'smile' | 'grin' | 'o' | 'flat';

/** A colour, or `$status` for the rig's status-coloured part (Bolt's bulb). */
export type Paint = string;

/** `shade` marks the silhouette: the renderer lays the body's light-to-shadow gradient over it. */
type Stroke = { fill?: Paint; stroke?: Paint; width?: number; opacity?: number; shade?: boolean };
export type Shape =
  | ({ kind: 'path'; d: string } & Stroke)
  | ({ kind: 'circle'; cx: number; cy: number; r: number } & Stroke)
  | ({ kind: 'ellipse'; cx: number; cy: number; rx: number; ry: number } & Stroke)
  | ({ kind: 'rect'; x: number; y: number; w: number; h: number; r: number } & Stroke);

export type Point = { x: number; y: number };

/** The parts that move on their own: limbs rotate about their pivot, the eyes squash to blink. */
export type MascotLimb = 'armL' | 'armR' | 'legL' | 'legR';
export type MascotPart = MascotLimb | 'body' | 'eyes' | 'mouth' | 'accent' | 'badge';

/**
 * One character, drawn in a 100 x 100 box. Every limb is drawn hanging straight down from its pivot; the pose
 * rotates it. Arm L is the one on the viewer's left, which waves from a right-edge dock.
 */
export interface MascotRig {
  id: string;
  name: string;
  blurb: string;
  body: Shape[];
  accent: Shape[];
  limbs: Record<MascotLimb, Shape[]>;
  eyes: Record<MascotEyes, Shape[]>;
  mouth: Record<MascotMouth, Shape[]>;
  pivots: Record<MascotLimb, Point> & { eyes: Point };
  /** How far a hand is from its shoulder pivot: the dragged mascot hangs from its right hand. */
  armLength: number;
  /** Where the status badge sits. */
  badge: Point;
}

/** Limb angles in degrees, 0 hanging down, positive turned outward from the body. */
export type MascotPoseSpec = Record<MascotLimb, number> & { eyes: MascotEyes; mouth: MascotMouth };

export const POSES: Record<MascotPose, MascotPoseSpec> = {
  docked: { armL: 145, armR: 12, legL: 6, legR: -4, eyes: 'happy', mouth: 'smile' },
  waving: { armL: 160, armR: 14, legL: 4, legR: -2, eyes: 'open', mouth: 'grin' },
  dangling: { armL: 30, armR: 150, legL: 14, legR: -6, eyes: 'wide', mouth: 'o' },
  'needs-you': { armL: 170, armR: 18, legL: 4, legR: 4, eyes: 'wide', mouth: 'smile' },
  working: { armL: 52, armR: 52, legL: 4, legR: 4, eyes: 'focus', mouth: 'flat' },
  idle: { armL: 10, armR: 10, legL: 3, legR: 3, eyes: 'open', mouth: 'smile' },
  celebrating: { armL: 135, armR: 135, legL: 12, legR: 12, eyes: 'happy', mouth: 'grin' },
  thinking: { armL: 6, armR: 150, legL: 3, legR: -3, eyes: 'open', mouth: 'flat' },
  sleepy: { armL: 4, armR: 4, legL: 2, legR: 2, eyes: 'sleepy', mouth: 'flat' },
  oops: { armL: 115, armR: 115, legL: 14, legR: -10, eyes: 'wide', mouth: 'o' },
  peeking: { armL: 150, armR: 88, legL: 0, legR: 0, eyes: 'happy', mouth: 'grin' },
  leaning: { armL: 178, armR: 140, legL: 6, legR: -4, eyes: 'happy', mouth: 'grin' },
  landing: { armL: 70, armR: 70, legL: 22, legR: 22, eyes: 'wide', mouth: 'grin' },
};

/** The on-screen rotation of a limb: an outward turn is clockwise on the left side and anticlockwise on the right. */
export function limbRotation(limb: MascotLimb, outward: number): number {
  return limb === 'armL' || limb === 'legL' ? outward : -outward;
}

/** The status a pose shows when nothing else says otherwise. */
export function statusOfPose(pose: MascotPose): MascotStatus {
  return pose === 'needs-you' ? 'needs-you' : pose === 'working' ? 'working' : 'idle';
}

export const STATUS_COLORS: Record<MascotStatus, string> = {
  idle: '#FFD25A',
  working: '#34C759',
  'needs-you': '#FF4D4F',
};
