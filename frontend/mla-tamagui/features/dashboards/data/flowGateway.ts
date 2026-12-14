import { FLOW_REPORT_URL, flowCatalogSchema, flowFixtureSchema } from '../domain/flowReport';
import type { FlowGateway } from '../domain/ports';
import { fetchAndParse, type FetchLike } from './reportingGateway';

export function createHttpFlowGateway(fetchImpl: FetchLike = fetch): FlowGateway {
  return {
    getCatalog: () => fetchAndParse(fetchImpl, FLOW_REPORT_URL + 'native/catalog.json', 'getFlowCatalog', flowCatalogSchema),
    getFixture: (id) => fetchAndParse(fetchImpl, FLOW_REPORT_URL + 'native/' + id + '.json', 'getFlowFixture', flowFixtureSchema),
  };
}
