import { readFileSync } from 'node:fs';
import { relative, resolve } from 'node:path';
import { createVitest } from 'vitest/node';

const app = resolve('frontend/mla-tamagui');
const skin = process.env.FLOW_SKIN;
if (!skin || !/^[a-z]+$/.test(skin)) throw new Error('FLOW_SKIN must name a skin package');
const adapter = resolve(`frontend/libraries/${skin}-skin`);
const { exports } = JSON.parse(readFileSync(resolve(adapter, 'package.json'), 'utf8')) as { exports: Record<string, string> };

process.chdir(app);
const vitest = await createVitest('test', {
  config: 'vitest.flow.config.ts', configLoader: 'runner', run: true, watch: false,
  reporters: ['dot'], related: Object.values(exports).map((file) => resolve(adapter, file)),
});
try {
  const selected = await vitest.getRelevantTestSpecifications();
  process.stdout.write(JSON.stringify(selected.map(({ moduleId }) => relative(app, moduleId)).sort()));
} finally {
  await vitest.close();
}
