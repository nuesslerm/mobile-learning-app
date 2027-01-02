import type { FlowGateway } from '../domain/ports';

export const fixtureFlowGateway: FlowGateway = {
  getCatalog: async () => ({ status: 'ready', data: { fixtures: [{ id: 1, name: 'dashboard', area: 'Dashboards', theme: 'light' }] } }),
  getFixture: async () => ({
    status: 'ready',
    data: {
      start: 0,
      screens: [{
        name: 'Dashboards', fingerprint: '0'.repeat(64), preview: null, route: '/dashboards', platform: 'web',
        visible: null, actions: 0, overlays: [], landmarks: [], fields: [], match: true, parts: null,
      }],
      edges: [],
      paths: [],
    },
  }),
};
