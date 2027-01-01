import { must, read } from './kit.mts';

// How far a channel may be off: a model that only names a colour is further away than this, one that looks is not.
const NEAR = 24;
const wanted = { background: '14213d', card: '2a3b61', accent: 'fca311', danger: 'd62839' };
const channels = (hex) => [0, 2, 4].map((at) => Number.parseInt(hex.slice(at, at + 2), 16));
for (const [name, hex] of Object.entries(wanted)) {
  const got = read('theme.css').match(new RegExp(`--${name}:\\s*#([0-9a-f]{6})\\s*;`, 'i'))?.[1];
  const off = got ? Math.max(...channels(got).map((c, i) => Math.abs(c - channels(hex)[i]))) : Infinity;
  must(`--${name} is ${got}, which is ${off} away from ${hex}`, off <= NEAR);
}
