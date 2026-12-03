import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

const app = fileURLToPath(new URL('../../', import.meta.url));

// Provider-only layouts of the app root: they mount the skin, the stack and the drawer, and no screen.
const ROOT_LAYOUTS = ['app/_layout.tsx', 'app/(app)/_layout.tsx', 'app/(app)/(content)/_layout.tsx'];

function tsxFiles(dir: string, skipTests = true): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir).flatMap((entry) => {
    const path = join(dir, entry);
    if (entry === 'node_modules' || (skipTests && entry === '__tests__')) return [];
    return statSync(path).isDirectory() ? tsxFiles(path, skipTests) : path.endsWith('.tsx') ? [path] : [];
  });
}

const rel = (path: string): string => relative(app, path);
const stem = (file: string): string => file.replace(/\.tsx$/, '');

type Route = { file: string; id: string };

const features = readdirSync(join(app, 'features')).filter((name) => statSync(join(app, 'features', name)).isDirectory());
const featureRoutes: Route[] = features.flatMap((feature) =>
  ['routes', 'src/routes'].flatMap((root) =>
    tsxFiles(join(app, 'features', feature, root)).map((path) => ({ file: rel(path), id: `${feature}/${stem(relative(join(app, 'features', feature, root), path))}` }))
  )
);

const isFeatureReexport = (source: string): boolean => /^export \{[^}]*\} from '(@\/features|@feature)\//m.test(source);
const shellRoutes: Route[] = tsxFiles(join(app, 'app'))
  .map(rel)
  .filter((file) => !/(^|\/)\+[^/]+\.tsx$/.test(file) && !ROOT_LAYOUTS.includes(file))
  .filter((file) => !isFeatureReexport(readFileSync(join(app, file), 'utf8')))
  .map((file) => ({ file, id: `shell/${stem(file.replace(/^app\//, '')).split('/').filter((segment) => !/^\(.*\)$/.test(segment)).join('/')}` }));

const budgetTest = (dir: string): boolean => tsxFiles(join(app, dir), false).some((path) => path.endsWith('renderBudgets.flow.test.tsx'));

describe('every route and feature root carries a Profiler', () => {
  it.each([...featureRoutes, ...shellRoutes])('given $file, when its source is read, then its default export is profiledRoute with the id $id', ({ file, id }) => {
    const source = readFileSync(join(app, file), 'utf8');

    expect(source).toContain(`export default profiledRoute('${id}', `);
  });

  it('given the route files of the app, when the ones that only re-export a feature route are set aside, then at least the shell screens remain', () => {
    expect(shellRoutes.length).toBeGreaterThan(0);
  });
});

describe('the package that owns a route holds its flow test', () => {
  it.each(features.filter((feature) => featureRoutes.some((route) => route.id.startsWith(`${feature}/`))))(
    'given the feature %s has routes, when its folder is searched, then it holds renderBudgets.flow.test.tsx',
    (feature) => {
      expect(budgetTest(`features/${feature}`)).toBe(true);
    }
  );

  it('given routes only the shell owns, when tests/flow is searched, then it holds renderBudgets.flow.test.tsx', () => {
    expect(budgetTest('tests/flow')).toBe(true);
  });
});
