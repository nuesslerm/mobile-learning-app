import {
  limbRotation,
  POSES,
  STATUS_COLORS,
  type MascotPart,
  type MascotPose,
  type MascotRig,
  type MascotStatus,
  type Point,
  type Shape,
} from './rig';

/** One drawn layer of a rig: its shapes, the pivot it turns about and its turn for the pose, in degrees on screen. */
export interface MascotLayer {
  part: MascotPart;
  /** Which drawing of the part the pose shows: the eyes' or the mouth's expression. */
  variant?: string;
  shapes: Shape[];
  origin: Point;
  rotate: number;
}

function badgeShapes(at: Point, status: MascotStatus): Shape[] {
  if (status === 'needs-you') {
    return [
      { kind: 'circle', cx: at.x, cy: at.y, r: 9, fill: '#FFFFFF' },
      { kind: 'circle', cx: at.x, cy: at.y, r: 7.4, fill: STATUS_COLORS['needs-you'] },
      { kind: 'rect', x: at.x - 1.3, y: at.y - 4.6, w: 2.6, h: 6, r: 1.3, fill: '#FFFFFF' },
      { kind: 'circle', cx: at.x, cy: at.y + 3.4, r: 1.4, fill: '#FFFFFF' },
    ];
  }
  if (status === 'working') {
    return [
      { kind: 'circle', cx: at.x, cy: at.y, r: 7, fill: STATUS_COLORS.working, opacity: 0.25 },
      { kind: 'circle', cx: at.x, cy: at.y, r: 4.2, fill: STATUS_COLORS.working, stroke: '#FFFFFF', width: 1.6 },
    ];
  }
  return [];
}

/** The rig in a pose, back to front: legs, the right arm, the body and face, then the waving left arm and the badge. */
export function composeMascot(rig: MascotRig, pose: MascotPose, status: MascotStatus): MascotLayer[] {
  const spec = POSES[pose];
  const limb = (part: 'armL' | 'armR' | 'legL' | 'legR'): MascotLayer => ({
    part,
    shapes: rig.limbs[part],
    origin: rig.pivots[part],
    rotate: limbRotation(part, spec[part]),
  });
  const still = (part: MascotPart, shapes: Shape[], origin: Point = rig.pivots.eyes, variant?: string): MascotLayer => ({ part, variant, shapes, origin, rotate: 0 });
  return [
    limb('legL'),
    limb('legR'),
    limb('armR'),
    still('accent', rig.accent),
    still('body', rig.body),
    still('eyes', rig.eyes[spec.eyes], rig.pivots.eyes, spec.eyes),
    still('mouth', rig.mouth[spec.mouth], rig.pivots.eyes, spec.mouth),
    limb('armL'),
    still('badge', badgeShapes(rig.badge, status), rig.badge),
  ];
}

/** Where the right hand is in a pose, in the rig's 100 x 100 box: the dragged mascot hangs from it. */
export function handPoint(rig: MascotRig, pose: MascotPose): Point {
  const outward = (POSES[pose].armR * Math.PI) / 180;
  const shoulder = rig.pivots.armR;
  return { x: shoulder.x + rig.armLength * Math.sin(outward), y: shoulder.y + rig.armLength * Math.cos(outward) };
}

/** A `$status` paint resolves to the status colour; every other paint is a colour already. */
export function resolvePaint(paint: string | undefined, status: MascotStatus): string | undefined {
  return paint === '$status' ? STATUS_COLORS[status] : paint;
}

/** Any shape as one SVG path, so a renderer needs a single primitive. */
export function shapePath(shape: Shape): string {
  switch (shape.kind) {
    case 'path':
      return shape.d;
    case 'circle':
      return ellipsePath(shape.cx, shape.cy, shape.r, shape.r);
    case 'ellipse':
      return ellipsePath(shape.cx, shape.cy, shape.rx, shape.ry);
    case 'rect': {
      const { x, y, w, h } = shape;
      const r = Math.min(shape.r, w / 2, h / 2);
      return `M${x + r} ${y} H${x + w - r} A${r} ${r} 0 0 1 ${x + w} ${y + r} V${y + h - r} A${r} ${r} 0 0 1 ${x + w - r} ${y + h} H${x + r} A${r} ${r} 0 0 1 ${x} ${y + h - r} V${y + r} A${r} ${r} 0 0 1 ${x + r} ${y} Z`;
    }
  }
}

function ellipsePath(cx: number, cy: number, rx: number, ry: number): string {
  return `M${cx - rx} ${cy} A${rx} ${ry} 0 1 0 ${cx + rx} ${cy} A${rx} ${ry} 0 1 0 ${cx - rx} ${cy} Z`;
}
