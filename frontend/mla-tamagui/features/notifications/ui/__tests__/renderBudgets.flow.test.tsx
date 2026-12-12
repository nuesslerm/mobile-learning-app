/// <reference types="vite/client" />
import { defineRouteBudgets } from '@lib/flow-test-harness';

import { app } from '../../../../tests/flow/app';
import { ROUTE_BUDGETS } from './renderBudgets.data';

defineRouteBudgets({
  owner: 'notifications',
  app,
  routeFiles: Object.keys(import.meta.glob('../../routes/**/*.tsx')),
  routesRoot: '../../routes/',
  budgets: ROUTE_BUDGETS,
});
