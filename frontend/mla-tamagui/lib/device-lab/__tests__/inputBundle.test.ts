import path from 'node:path';
import { buildSync } from 'esbuild';
import { expect, it } from 'vitest';

it.each([
  ['0', '0', false],
  ['0', '1', false],
  ['1', '0', false],
  ['1', '1', true],
] as const)('Given device lab %s and device inputs %s, when packaging the app, then only an opted-in build can load the input service', (lab, inputs, enabled) => {
  const bundle = buildSync({
    entryPoints: ['_layout.tsx', '+native-intent.ts'].map((file) => path.resolve(__dirname, '../../../app', file)),
    write: false,
    outdir: 'dist',
    bundle: true,
    minify: true,
    external: ['*'],
    define: {
      'process.env.EXPO_PUBLIC_DEVICE_LAB': JSON.stringify(lab),
      'process.env.EXPO_PUBLIC_DEVICE_INPUTS': JSON.stringify(inputs),
    },
  });
  const emitted = bundle.outputFiles.map((file) => file.text).join('\n');
  expect(emitted.includes('device-lab/InputSession')).toBe(enabled);
  expect(emitted.includes('wfInput')).toBe(enabled);
});
