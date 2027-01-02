import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import type { CreateNodes } from 'nx/src/project-graph/plugins';

const build = 'vite build --outDir "$PWD/dist" --emptyOutDir';

export const createNodes: CreateNodes = [
  '**/package.json',
  (files, _options, { workspaceRoot }) => files.flatMap((file) => {
    if (file.startsWith('references/')) return [];
    const manifest = JSON.parse(readFileSync(join(workspaceRoot, file), 'utf8')) as {
      name?: string;
      scripts?: { build?: string };
    };
    if (!manifest.scripts?.build?.startsWith('vite build')) return [];
    if (manifest.scripts.build !== build) {
      throw new Error(`${file}: the Vite build script must be ${build}`);
    }
    if (!manifest.name) throw new Error(`${file}: Vite builds require a package name`);
    const root = dirname(file);
    return [[file, {
      projects: {
        [root]: {
          namedInputs: {
            // what the build reads besides sources; a test that runs what it built names this too
            viteBuild: [
              'platform',
              '{workspaceRoot}/patches/**/*',
              '{workspaceRoot}/tooling/build-engine/vite-env.ts',
              { runtime: `node --disable-warning=MODULE_TYPELESS_PACKAGE_JSON tooling/build-engine/vite-env.ts '${root.replaceAll("'", "'\\''")}'` },
            ],
          },
          targets: {
            build: {
              cache: true,
              executor: 'nx:run-script',
              options: { script: 'build' },
              inputs: ['production', '^production', 'viteBuild'],
              outputs: ['{projectRoot}/dist'],
              metadata: { job: 'build', tags: [`package:${manifest.name}`, 'language:typescript'] },
            },
          },
        },
      },
    }]];
  }),
];
