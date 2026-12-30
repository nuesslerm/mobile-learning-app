import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const root = process.argv[2];
const { loadEnv } = createRequire(resolve(root, 'package.json'))('vite') as {
  loadEnv: (mode: string, dir: string) => Record<string, string>;
};
const env = Object.entries(loadEnv('production', root)).sort(([first], [second]) => first.localeCompare(second));
const input = JSON.stringify({ env, nodeEnv: process.env.NODE_ENV, dotenvNodeEnv: process.env.VITE_USER_NODE_ENV });
process.stdout.write(createHash('sha256').update(input).digest('hex'));
