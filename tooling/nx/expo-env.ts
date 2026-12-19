import { createHash } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const app = 'frontend/mla-tamagui';
const buildVariables = new Set(['BABEL_ENV', 'CI', 'NODE_ENV', 'TAMAGUI_COMPILER']);
const env = Object.keys(process.env)
  .filter((name) => name.startsWith('EXPO_') || buildVariables.has(name))
  .sort()
  .map((name) => [name, process.env[name]]);
const dotenv = readdirSync(app)
  .filter((name) => /^\.env(?:\.(?:development|production))?(?:\.local)?$/.test(name))
  .sort()
  .map((name) => [name, readFileSync(join(app, name), 'utf8')]);

process.stdout.write(createHash('sha256').update(JSON.stringify({ env, dotenv })).digest('hex'));
