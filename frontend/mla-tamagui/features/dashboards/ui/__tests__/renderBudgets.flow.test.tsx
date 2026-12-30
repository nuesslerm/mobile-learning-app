/// <reference types="vite/client" />
import { defineRouteBudgets } from '@lib/flow-test-harness';
import { ciReportEnvelopeSchema } from '@db/ci-store';
import { realCiReportTests } from '@db/ci-store/testing';
import { perfReportEnvelopeSchema } from '@db/perf-store';
import { realPerfReport } from '@db/perf-store/testing';

import { createFixtureCiGateway } from '../../data/ciGateway';
import { createFixturePerfGateway } from '../../data/perfGateway';
import { fixtureFlowGateway } from '../../testing/flowGateway';
import { cacheCosts, runPage } from '../../testing/runPages';
import { app } from '../../../../tests/flow/app';
import { ROUTE_BUDGETS } from './renderBudgets.data';

// The report URLs default to the Pages site: without these doubles a budget would time a live fetch.
defineRouteBudgets({
  owner: 'dashboards',
  app,
  routeFiles: Object.keys(import.meta.glob('../../routes/**/*.tsx')),
  routesRoot: '../../routes/',
  budgets: ROUTE_BUDGETS,
  overrides: {
    dashboards: {
      ciGateway: createFixtureCiGateway(ciReportEnvelopeSchema.parse(realCiReportTests), [runPage('77')], cacheCosts),
      perfGateway: createFixturePerfGateway(perfReportEnvelopeSchema.parse(realPerfReport)),
      flowGateway: fixtureFlowGateway,
    },
  },
});
