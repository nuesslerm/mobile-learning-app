/// <reference types="vite/client" />
import { defineRouteBudgets } from '@lib/flow-test-harness';

import { app } from '../../app';
import { ROUTE_BUDGETS } from '../../renderBudgets.data';

// A feature's routes are budgeted in the feature; what stays here is what shell owns (`ds-golden-tests`, `showcase`, `settings/index`).
const OWNED_BY_A_FEATURE =
  /\/(coding-agent|dashboards|leetcode|tamil)\/|\/settings\/(about|appearance|notifications|profile|storage)\.tsx$|\/\(content\)\/index\.tsx$/;

defineRouteBudgets({
  owner: 'shell',
  app,
  routeFiles: Object.keys(import.meta.glob('../../../../app/**/*.tsx')).filter((file) => !OWNED_BY_A_FEATURE.test(file)),
  routesRoot: '../../../../app/',
  budgets: ROUTE_BUDGETS,
  mountsRoot: false,
});
