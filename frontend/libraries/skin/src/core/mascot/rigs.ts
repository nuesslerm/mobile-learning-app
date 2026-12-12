import { beadEyes, cheeks, lids, limb, mouths, OUTLINE, toonEyes } from './draw';
import type { MascotRig, Point } from './rig';

const limbs = (
  arms: [Point, Point],
  armLength: number,
  armColor: string,
  legs: [Point, Point],
  legLength: number,
  legColor: string,
  ink: string,
) => ({
  armL: limb(arms[0], armLength, armColor, ink, 'hand'),
  armR: limb(arms[1], armLength, armColor, ink, 'hand'),
  legL: limb(legs[0], legLength, legColor, ink, 'foot'),
  legR: limb(legs[1], legLength, legColor, ink, 'foot'),
});

// A: a round jelly with a sprout curl, the friendliest silhouette of the five.
const PIP_INK = '#3B2A8C';
const pip: MascotRig = {
  id: 'pip',
  name: 'Pip',
  blurb: 'A jelly blob with a sprout curl',
  body: [
    { kind: 'path', d: 'M50 22 C69 22 80 37 80 55 C80 72 67 82 50 82 C33 82 20 72 20 55 C20 37 31 22 50 22 Z', fill: '#8F7BFF', stroke: PIP_INK, width: OUTLINE, shade: true },
    { kind: 'path', d: 'M27 66 C33 77 45 79 50 79 C62 79 72 74 76 64 C70 71 60 74 50 74 C40 74 32 71 27 66 Z', fill: '#6E58F0', opacity: 0.55 },
    { kind: 'ellipse', cx: 50, cy: 66, rx: 18, ry: 10, fill: '#B9ADFF', opacity: 0.75 },
    ...cheeks(50, 58, 19),
  ],
  accent: [
    { kind: 'path', d: 'M49 23 C48 15 53 10 60 10', stroke: PIP_INK, width: 5.6 },
    { kind: 'path', d: 'M49 23 C48 15 53 10 60 10', stroke: '#6E58F0', width: 3 },
    { kind: 'circle', cx: 61, cy: 10, r: 4.6, fill: PIP_INK },
    { kind: 'circle', cx: 61, cy: 10, r: 3.2, fill: '#C6BBFF' },
  ],
  limbs: limbs([{ x: 22, y: 58 }, { x: 78, y: 58 }], 13, '#6E58F0', [{ x: 39, y: 79 }, { x: 61, y: 79 }], 8, '#6E58F0', PIP_INK),
  eyes: toonEyes(50, 47, 10, '#1C1B2E'),
  mouth: mouths(50, 57, '#1C1B2E'),
  pivots: { armL: { x: 22, y: 58 }, armR: { x: 78, y: 58 }, legL: { x: 39, y: 79 }, legR: { x: 61, y: 79 }, eyes: { x: 50, y: 47 } },
  armLength: 13,
  badge: { x: 80, y: 26 },
};

// B: a boxy robot whose antenna bulb is the status light.
const BOLT_INK = '#17507F';
const bolt: MascotRig = {
  id: 'bolt',
  name: 'Bolt',
  blurb: 'A tiny robot whose antenna bulb shows the status',
  body: [
    { kind: 'rect', x: 17, y: 46, w: 7, h: 15, r: 3, fill: '#2C8FE0', stroke: BOLT_INK, width: OUTLINE },
    { kind: 'rect', x: 76, y: 46, w: 7, h: 15, r: 3, fill: '#2C8FE0', stroke: BOLT_INK, width: OUTLINE },
    { kind: 'rect', x: 22, y: 30, w: 56, h: 49, r: 16, fill: '#4DB2FF', stroke: BOLT_INK, width: OUTLINE, shade: true },
    { kind: 'path', d: 'M23 62 C25 73 32 78 40 78 L60 78 C68 78 75 73 77 62 C73 70 67 73 60 73 L40 73 C33 73 27 70 23 62 Z', fill: '#2C8FE0', opacity: 0.6 },
    { kind: 'rect', x: 29, y: 37, w: 42, h: 27, r: 9, fill: '#10233A', stroke: BOLT_INK, width: 1.4 },
    { kind: 'rect', x: 37, y: 68, w: 26, h: 4.5, r: 2.25, fill: '#B7DEFF', opacity: 0.9 },
  ],
  accent: [
    { kind: 'path', d: 'M50 30 L50 18', stroke: BOLT_INK, width: 4 },
    { kind: 'circle', cx: 50, cy: 14, r: 8.5, fill: '$status', opacity: 0.28 },
    { kind: 'circle', cx: 50, cy: 14, r: 5, fill: '$status', stroke: BOLT_INK, width: 1.6 },
    { kind: 'circle', cx: 48.4, cy: 12.4, r: 1.4, fill: '#FFFFFF', opacity: 0.8 },
  ],
  limbs: limbs([{ x: 22, y: 60 }, { x: 78, y: 60 }], 12, '#2C8FE0', [{ x: 39, y: 78 }, { x: 61, y: 78 }], 8, '#2C8FE0', BOLT_INK),
  eyes: {
    open: [
      { kind: 'rect', x: 37, y: 44.5, w: 6, h: 9, r: 3, fill: '#6EF2FF' },
      { kind: 'rect', x: 57, y: 44.5, w: 6, h: 9, r: 3, fill: '#6EF2FF' },
    ],
    wide: [
      { kind: 'circle', cx: 40, cy: 49, r: 5, stroke: '#6EF2FF', width: 2.2 },
      { kind: 'circle', cx: 60, cy: 49, r: 5, stroke: '#6EF2FF', width: 2.2 },
      { kind: 'circle', cx: 40, cy: 49, r: 1.8, fill: '#6EF2FF' },
      { kind: 'circle', cx: 60, cy: 49, r: 1.8, fill: '#6EF2FF' },
    ],
    happy: [
      { kind: 'path', d: 'M36 51 Q40 44 44 51', stroke: '#6EF2FF', width: 2.6 },
      { kind: 'path', d: 'M56 51 Q60 44 64 51', stroke: '#6EF2FF', width: 2.6 },
    ],
    focus: [
      { kind: 'rect', x: 35.5, y: 48, w: 9, h: 3, r: 1.5, fill: '#6EF2FF' },
      { kind: 'rect', x: 55.5, y: 48, w: 9, h: 3, r: 1.5, fill: '#6EF2FF' },
    ],
    sleepy: lids(50, 50, 10, '#6EF2FF'),
  },
  mouth: mouths(50, 57, '#6EF2FF', '#10233A'),
  pivots: { armL: { x: 22, y: 60 }, armR: { x: 78, y: 60 }, legL: { x: 39, y: 78 }, legR: { x: 61, y: 78 }, eyes: { x: 50, y: 49 } },
  armLength: 12,
  badge: { x: 80, y: 28 },
};

// C: a pale ghost with a scalloped hem and two trailing wisps for legs.
const WISP_INK = '#5B5DA8';
const wisp: MascotRig = {
  id: 'wisp',
  name: 'Wisp',
  blurb: 'A shy little ghost with a scalloped hem',
  body: [
    {
      kind: 'path',
      d: 'M25 55 C25 33 37 22 50 22 C63 22 75 33 75 55 L75 76 Q69.5 84 63.75 77 Q58 70 50 77 Q42 84 36.25 77 Q30.5 70 25 76 Z',
      fill: '#F4F5FF',
      stroke: WISP_INK,
      width: OUTLINE,
      shade: true,
    },
    { kind: 'path', d: 'M64 27 C71 33 73 42 73 55 L73 72 Q69 77 65 73 C68 60 69 40 64 27 Z', fill: '#C9CCF5', opacity: 0.7 },
    ...cheeks(50, 56, 17),
  ],
  accent: [],
  limbs: limbs([{ x: 26, y: 56 }, { x: 74, y: 56 }], 8, '#E4E6FF', [{ x: 43, y: 78 }, { x: 57, y: 78 }], 5, '#E4E6FF', WISP_INK),
  eyes: beadEyes(50, 46, 9, '#2A2850'),
  mouth: mouths(50, 55, '#2A2850'),
  pivots: { armL: { x: 26, y: 56 }, armR: { x: 74, y: 56 }, legL: { x: 43, y: 78 }, legR: { x: 57, y: 78 }, eyes: { x: 50, y: 46 } },
  armLength: 8,
  badge: { x: 76, y: 26 },
};

// D: a coffee mug with a handle on its back and steam rising off the rim.
const BREW_INK = '#6B3A1E';
const brew: MascotRig = {
  id: 'brew',
  name: 'Brew',
  blurb: 'A warm mug of coffee that steams while it thinks',
  body: [
    { kind: 'path', d: 'M73 41 C87 41 87 63 72 63', stroke: BREW_INK, width: 7.6 },
    { kind: 'path', d: 'M73 41 C87 41 87 63 72 63', stroke: '#FFF1DE', width: 3.4 },
    { kind: 'path', d: 'M26 32 L74 32 L72 72 C72 78 67 81 61 81 L39 81 C33 81 28 78 28 72 Z', fill: '#FFF1DE', stroke: BREW_INK, width: OUTLINE, shade: true },
    { kind: 'path', d: 'M27.4 62 L72.6 62 L72.3 69 L27.7 69 Z', fill: '#FF8A4C' },
    { kind: 'path', d: 'M62 34 L72 34 L70.4 72 C70 77 66 79 61 79 L58 79 C64 76 66 70 66 64 Z', fill: '#F2D6B8', opacity: 0.8 },
    { kind: 'ellipse', cx: 50, cy: 32, rx: 24, ry: 5.2, fill: '#FFF1DE', stroke: BREW_INK, width: OUTLINE },
    { kind: 'ellipse', cx: 50, cy: 32.6, rx: 19.5, ry: 3.4, fill: '#8A5A3B' },
    ...cheeks(50, 57, 16, '#FF9F8A'),
  ],
  accent: [
    { kind: 'path', d: 'M41 24 C38 20 44 17 41 12', stroke: '#B8BDCC', width: 2.6, opacity: 0.9 },
    { kind: 'path', d: 'M51 25 C48 20 55 16 51 9', stroke: '#B8BDCC', width: 2.6, opacity: 0.9 },
    { kind: 'path', d: 'M60 24 C57 20 63 17 60 13', stroke: '#B8BDCC', width: 2.6, opacity: 0.9 },
  ],
  limbs: limbs([{ x: 28, y: 52 }, { x: 72, y: 66 }], 12, '#F2D6B8', [{ x: 40, y: 80 }, { x: 60, y: 80 }], 7, '#8A5A3B', BREW_INK),
  eyes: beadEyes(50, 47, 9, '#3A2416', 2.9, 3.6),
  mouth: mouths(50, 54, '#3A2416'),
  pivots: { armL: { x: 28, y: 52 }, armR: { x: 72, y: 66 }, legL: { x: 40, y: 80 }, legR: { x: 60, y: 80 }, eyes: { x: 50, y: 47 } },
  armLength: 12,
  badge: { x: 80, y: 26 },
};

// E: a bean-shaped seedling with two leaves, taller than it is wide.
const SPROUT_INK = '#1F6B3A';
const sprout: MascotRig = {
  id: 'sprout',
  name: 'Sprout',
  blurb: 'A seedling that grew two leaves and a lot of curiosity',
  body: [
    { kind: 'path', d: 'M50 28 C66 28 76 44 76 60 C76 74 65 82 50 82 C35 82 24 74 24 60 C24 44 34 28 50 28 Z', fill: '#6BD48A', stroke: SPROUT_INK, width: OUTLINE, shade: true },
    { kind: 'path', d: 'M64 33 C72 41 75 51 75 61 C75 72 67 80 56 81 C66 75 70 65 70 56 C70 47 68 39 64 33 Z', fill: '#47B96A', opacity: 0.6 },
    { kind: 'ellipse', cx: 50, cy: 68, rx: 14, ry: 9, fill: '#B5F0C5', opacity: 0.7 },
    ...cheeks(50, 61, 17, '#FF9A7A'),
  ],
  accent: [
    { kind: 'path', d: 'M50 29 L50 20', stroke: SPROUT_INK, width: 3.2 },
    { kind: 'path', d: 'M50 22 C43 11 32 13 30 19 C36 25 45 25 50 22 Z', fill: '#3FB66A', stroke: SPROUT_INK, width: 1.8 },
    { kind: 'path', d: 'M50 20 C56 8 69 9 71 15 C66 22 56 23 50 20 Z', fill: '#5ED07F', stroke: SPROUT_INK, width: 1.8 },
    { kind: 'path', d: 'M52 19 C57 15 63 13 67 14', stroke: SPROUT_INK, width: 1, opacity: 0.6 },
  ],
  limbs: limbs([{ x: 26, y: 61 }, { x: 74, y: 61 }], 11, '#47B96A', [{ x: 41, y: 80 }, { x: 59, y: 80 }], 7, '#47B96A', SPROUT_INK),
  eyes: beadEyes(50, 51, 9.5, '#16281C', 3.4, 4.4),
  mouth: mouths(50, 62, '#16281C'),
  pivots: { armL: { x: 26, y: 61 }, armR: { x: 74, y: 61 }, legL: { x: 41, y: 80 }, legR: { x: 59, y: 80 }, eyes: { x: 50, y: 51 } },
  armLength: 11,
  badge: { x: 78, y: 30 },
};

/** The five, in the order Settings lists them; the first is the default. */
export const MASCOTS: readonly MascotRig[] = [pip, bolt, wisp, brew, sprout];
export type MascotId = 'pip' | 'bolt' | 'wisp' | 'brew' | 'sprout';
export const DEFAULT_MASCOT: MascotId = 'pip';

export function mascotRig(id: string): MascotRig {
  return MASCOTS.find((rig) => rig.id === id) ?? MASCOTS[0]!;
}

export function isMascotId(value: unknown): value is MascotId {
  return typeof value === 'string' && MASCOTS.some((rig) => rig.id === value);
}
