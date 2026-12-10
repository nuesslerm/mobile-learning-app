import { afterEach, describe, expect, it } from 'vitest';

import { composeMascot, handPoint } from '../mascot/compose';
import {
  DEFAULT_CHOICE,
  MASCOT_CHOICE_KEY,
  parseMascotChoice,
  configureMascotStorage,
  getMascotChoice,
  memoryMascotStorage,
  resetMascotChoice,
  setMascotChoice,
} from '../mascot/mascotChoice';
import { MASCOT_POSES, STATUS_COLORS } from '../mascot/rig';
import { DEFAULT_MASCOT, MASCOTS, mascotRig } from '../mascot/rigs';

afterEach(() => resetMascotChoice());

describe('The mascot rigs', () => {
  it('Given the five rigs, when they are listed, then each has its own id and name and the first is the default', () => {
    expect(MASCOTS).toHaveLength(5);
    expect(new Set(MASCOTS.map((rig) => rig.id)).size).toBe(5);
    expect(new Set(MASCOTS.map((rig) => rig.name)).size).toBe(5);
    expect(MASCOTS[0]!.id).toBe(DEFAULT_MASCOT);
  });

  it('Given every rig in every pose, when it is composed, then body, eyes, mouth and four limbs are drawn', () => {
    for (const rig of MASCOTS) {
      for (const pose of MASCOT_POSES) {
        const drawn = composeMascot(rig, pose, 'idle').filter((layer) => layer.shapes.length > 0).map((layer) => layer.part);
        expect(drawn).toEqual(expect.arrayContaining(['body', 'eyes', 'mouth', 'armL', 'armR', 'legL', 'legR']));
      }
    }
  });

  it('Given the waving pose, when composed, then the left arm is raised outward and the right one hangs nearly down', () => {
    const layers = composeMascot(mascotRig('pip'), 'waving', 'idle');
    expect(layers.find((layer) => layer.part === 'armL')!.rotate).toBeGreaterThan(90);
    expect(Math.abs(layers.find((layer) => layer.part === 'armR')!.rotate)).toBeLessThan(30);
  });

  it('Given the four added poses, when listed, then celebrating, thinking, sleepy and oops follow the first six', () => {
    expect(MASCOT_POSES.slice(6, 10)).toEqual(['celebrating', 'thinking', 'sleepy', 'oops']);
  });

  it('Given the three edge poses, when listed, then peeking, landing and leaning come last', () => {
    expect(MASCOT_POSES).toHaveLength(13);
    expect(MASCOT_POSES.slice(10)).toEqual(['peeking', 'landing', 'leaning']);
  });

  it('Given the peeking pose, when composed, then one forearm rests level on the bottom edge, the other is raised to wave, and the legs hang straight', () => {
    const layers = composeMascot(mascotRig('pip'), 'peeking', 'idle');
    const turn = (part: string) => layers.find((layer) => layer.part === part)!.rotate;
    expect(turn('armL')).toBeGreaterThan(140);
    expect(-turn('armR')).toBeGreaterThan(80);
    expect(-turn('armR')).toBeLessThan(100);
    expect(Math.abs(turn('legL')) + Math.abs(turn('legR'))).toBe(0);
  });

  it('Given the leaning pose, when composed, then the room arm is raised past upright to wave once the body tilts, and the wall arm reaches up to grip the frame', () => {
    const layers = composeMascot(mascotRig('pip'), 'leaning', 'idle');
    const turn = (part: string) => layers.find((layer) => layer.part === part)!.rotate;
    expect(turn('armL')).toBeGreaterThan(170);
    expect(-turn('armR')).toBeGreaterThan(120);
  });

  it('Given the landing pose, when composed, then the arms are out to catch the edge and the legs are spread', () => {
    const layers = composeMascot(mascotRig('pip'), 'landing', 'idle');
    const turn = (part: string) => layers.find((layer) => layer.part === part)!.rotate;
    expect(turn('armL')).toBeGreaterThan(50);
    expect(turn('legL') - turn('legR')).toBeGreaterThan(30);
  });

  it('Given the celebrating pose, when composed, then both arms are raised above the shoulders', () => {
    const layers = composeMascot(mascotRig('pip'), 'celebrating', 'idle');
    expect(layers.find((layer) => layer.part === 'armL')!.rotate).toBeGreaterThan(110);
    expect(layers.find((layer) => layer.part === 'armR')!.rotate).toBeLessThan(-110);
  });

  it('Given the thinking pose, when composed, then the right hand is raised beside the head, the left hangs, and the face is open-eyed and flat', () => {
    const layers = composeMascot(mascotRig('pip'), 'thinking', 'idle');
    expect(layers.find((layer) => layer.part === 'armR')!.rotate).toBeLessThan(-120);
    expect(Math.abs(layers.find((layer) => layer.part === 'armL')!.rotate)).toBeLessThan(30);
    expect(layers.find((layer) => layer.part === 'eyes')!.shapes).toEqual(mascotRig('pip').eyes.open);
  });

  it('Given every rig, when it is sleepy, then its eyes are closed lids, drawn as strokes with no fill', () => {
    for (const rig of MASCOTS) {
      const eyes = composeMascot(rig, 'sleepy', 'idle').find((layer) => layer.part === 'eyes')!.shapes;
      expect(eyes.length).toBeGreaterThan(0);
      expect(eyes).toEqual(rig.eyes.sleepy);
      expect(eyes.every((shape) => shape.stroke !== undefined && shape.fill === undefined)).toBe(true);
    }
  });

  it('Given a status, when composed, then only needs-you and working draw a badge', () => {
    const badge = (status: 'idle' | 'working' | 'needs-you') =>
      composeMascot(mascotRig('bolt'), 'idle', status).find((layer) => layer.part === 'badge')!.shapes;
    expect(badge('idle')).toHaveLength(0);
    expect(badge('working').some((shape) => shape.fill === STATUS_COLORS.working)).toBe(true);
    expect(badge('needs-you').some((shape) => shape.fill === STATUS_COLORS['needs-you'])).toBe(true);
  });

  it('Given the dangling pose, when the hand is placed, then it sits above and outside the shoulder', () => {
    for (const rig of MASCOTS) {
      const hand = handPoint(rig, 'dangling');
      expect(hand.y).toBeLessThan(rig.pivots.armR.y);
      expect(hand.x).toBeGreaterThan(rig.pivots.armR.x);
    }
  });

  it('Given an unknown id, when the rig is looked up, then the default is drawn', () => {
    expect(mascotRig('nope').id).toBe(DEFAULT_MASCOT);
  });
});

describe('The mascot choice', () => {
  it('Given a saved choice, when the store is wired to its storage, then it reads that choice back', async () => {
    await configureMascotStorage(memoryMascotStorage({ [MASCOT_CHOICE_KEY]: 'rendered:wisp' }));
    expect(getMascotChoice()).toEqual({ style: 'rendered', id: 'wisp' });
  });

  it('Given a pick, when it is set, then it is written to the storage', async () => {
    const storage = memoryMascotStorage();
    await configureMascotStorage(storage);
    setMascotChoice({ style: 'vector', id: 'brew' });
    expect(getMascotChoice()).toEqual({ style: 'vector', id: 'brew' });
    await Promise.resolve();
    expect(storage.values.get(MASCOT_CHOICE_KEY)).toBe('vector:brew');
  });

  it('Given a stored value that names no mascot, when the store reads it, then the default stays', async () => {
    await configureMascotStorage(memoryMascotStorage({ [MASCOT_CHOICE_KEY]: 'dragon' }));
    expect(getMascotChoice()).toEqual(DEFAULT_CHOICE);
  });

  it('Given a bare id saved before the two sets existed, when it is read, then it is a vector pick', () => {
    expect(parseMascotChoice('sprout')).toEqual({ style: 'vector', id: 'sprout' });
    expect(parseMascotChoice('clay:sprout')).toBeNull();
  });
});

describe('One path per shape', () => {
  it('Given a circle, an ellipse and a rounded rect, when each becomes a path, then it is closed and starts at its own edge', async () => {
    const { shapePath } = await import('../mascot/compose');
    expect(shapePath({ kind: 'circle', cx: 10, cy: 10, r: 4 })).toBe('M6 10 A4 4 0 1 0 14 10 A4 4 0 1 0 6 10 Z');
    expect(shapePath({ kind: 'ellipse', cx: 0, cy: 0, rx: 3, ry: 2 })).toMatch(/^M-3 0 A3 2 .* Z$/);
    expect(shapePath({ kind: 'rect', x: 0, y: 0, w: 10, h: 4, r: 9 })).toMatch(/^M2 0 H8 A2 2 .* Z$/);
  });
});
