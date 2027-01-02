import type { Handler, Message } from '@lib/use-case';

import type { FlowCatalog, FlowFixture } from '../../domain/flowReport';
import type { FlowGateway, ReportingResult } from '../../domain/ports';

type Ports = { flowGateway: FlowGateway };

export type LoadFlowCatalog = Message<'LoadFlowCatalog', Promise<ReportingResult<FlowCatalog>>>;
export const loadFlowCatalogHandler: Handler<LoadFlowCatalog, Ports> = (_, { flowGateway }) => flowGateway.getCatalog();

export type LoadFlowFixture = Message<'LoadFlowFixture', Promise<ReportingResult<FlowFixture>>> & { id: number };
export const loadFlowFixtureHandler: Handler<LoadFlowFixture, Ports> = ({ id }, { flowGateway }) => flowGateway.getFixture(id);
