/// <reference types="vite/client" />
import { defineRouteBudgets } from '@lib/flow-test-harness';

import { createFixturePorts } from '../testing';

import { app } from './flowApp';
import { ROUTE_BUDGETS } from './renderBudgets.data';

defineRouteBudgets({
  owner: 'coding-agent',
  app,
  routeFiles: Object.keys(import.meta.glob('../routes/**/*.tsx')),
  routesRoot: '../routes/',
  budgets: ROUTE_BUDGETS,
  overrides: { 'coding-agent': createFixturePorts() },
});
