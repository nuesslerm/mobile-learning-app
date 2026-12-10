import type { MascotEyes, MascotMouth, Point, Shape } from './rig';

/** Every outline in every rig has this width, so the five read as one family. */
export const OUTLINE = 2.4;

/** A limb hanging down from its pivot: an outlined rounded stroke ending in a hand or a foot. */
export function limb(at: Point, length: number, color: string, ink: string, end: 'hand' | 'foot', thickness = 6.5): Shape[] {
  const d = `M${at.x} ${at.y} L${at.x} ${at.y + length}`;
  const y = at.y + length;
  const tip = (grow: number, fill: string): Shape =>
    end === 'hand'
      ? { kind: 'circle', cx: at.x, cy: y, r: 4.4 + grow, fill }
      : { kind: 'ellipse', cx: at.x, cy: y + 1.5, rx: 5.6 + grow, ry: 3.6 + grow, fill };
  return [
    { kind: 'path', d, stroke: ink, width: thickness + OUTLINE * 2 },
    tip(OUTLINE, ink),
    { kind: 'path', d, stroke: color, width: thickness },
    tip(0, color),
  ];
}

export const cheeks = (cx: number, y: number, dx: number, fill = '#FF8FB1'): Shape[] => [
  { kind: 'ellipse', cx: cx - dx, cy: y, rx: 4.6, ry: 2.6, fill, opacity: 0.6 },
  { kind: 'ellipse', cx: cx + dx, cy: y, rx: 4.6, ry: 2.6, fill, opacity: 0.6 },
];

const pair = (cx: number, dx: number, draw: (x: number, side: -1 | 1) => Shape[]): Shape[] => [...draw(cx - dx, -1), ...draw(cx + dx, 1)];

const arcs = (cx: number, y: number, dx: number, ink: string, up: boolean, half = 4): Shape[] =>
  pair(cx, dx, (x) => [
    { kind: 'path', d: `M${x - half} ${y + (up ? 1.5 : -1)} Q${x} ${y + (up ? -4 : 3)} ${x + half} ${y + (up ? 1.5 : -1)}`, stroke: ink, width: 2.4 },
  ]);

/** Closed eyes: a shallow lid line, lower than the open eye, for the sleepy pose. */
export const lids = (cx: number, y: number, dx: number, ink: string, half = 3.6): Shape[] =>
  pair(cx, dx, (x) => [{ kind: 'path', d: `M${x - half} ${y + 1} Q${x} ${y + 2.8} ${x + half} ${y + 1}`, stroke: ink, width: 2.2 }]);

/** Cartoon eyes: a white with an outlined edge, a pupil and a glint. */
export function toonEyes(cx: number, y: number, dx: number, ink: string): Record<MascotEyes, Shape[]> {
  const white = (rx: number, ry: number, pupil: number, look: number): Shape[] =>
    pair(cx, dx, (x, side) => [
      { kind: 'ellipse', cx: x, cy: y, rx, ry, fill: '#FFFFFF', stroke: ink, width: 1.4 },
      { kind: 'circle', cx: x + side * look, cy: y + 0.8, r: pupil, fill: ink },
      { kind: 'circle', cx: x + side * look + 1.2, cy: y - 0.6, r: pupil * 0.38, fill: '#FFFFFF' },
    ]);
  return { open: white(4.6, 5.4, 2.8, 0.6), wide: white(5.4, 6.2, 2, 0), happy: arcs(cx, y, dx, ink, true), focus: arcs(cx, y + 1, dx, ink, false), sleepy: lids(cx, y + 1, dx, ink) };
}

/** Solid eyes with no white: an oval with a glint, as on a plush toy. */
export function beadEyes(cx: number, y: number, dx: number, ink: string, rx = 3.2, ry = 4.2): Record<MascotEyes, Shape[]> {
  const bead = (grow: number): Shape[] =>
    pair(cx, dx, (x) => [
      { kind: 'ellipse', cx: x, cy: y, rx: rx + grow, ry: ry + grow, fill: ink },
      { kind: 'circle', cx: x + 1.1, cy: y - 1.6, r: 1.3 + grow * 0.3, fill: '#FFFFFF' },
      { kind: 'circle', cx: x - 1, cy: y + 1.6, r: 0.6, fill: '#FFFFFF', opacity: 0.8 },
    ]);
  return { open: bead(0), wide: bead(1.2), happy: arcs(cx, y, dx, ink, true), focus: arcs(cx, y + 1, dx, ink, false), sleepy: lids(cx, y + 1, dx, ink) };
}

export function mouths(cx: number, y: number, ink: string, tongue = '#FF7A93'): Record<MascotMouth, Shape[]> {
  return {
    smile: [{ kind: 'path', d: `M${cx - 4.5} ${y} Q${cx} ${y + 4.5} ${cx + 4.5} ${y}`, stroke: ink, width: 2.2 }],
    grin: [
      { kind: 'path', d: `M${cx - 5} ${y - 0.5} Q${cx} ${y + 7} ${cx + 5} ${y - 0.5} Z`, fill: ink, stroke: ink, width: 1.2 },
      { kind: 'ellipse', cx, cy: y + 3.2, rx: 2.4, ry: 1.3, fill: tongue },
    ],
    o: [{ kind: 'ellipse', cx, cy: y + 1.5, rx: 2.6, ry: 3.2, fill: ink }],
    flat: [{ kind: 'path', d: `M${cx - 3.5} ${y + 1.5} L${cx + 3.5} ${y + 1.5}`, stroke: ink, width: 2.2 }],
  };
}
