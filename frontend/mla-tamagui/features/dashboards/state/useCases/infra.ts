import type { Handler, Message } from '@lib/use-case';

import type { ReportingGateway, ReportingResult, SeriesWindow } from '../../domain/ports';
import type { HeadroomResponse, MetricsCurrentResponse, MetricsSeriesResponse } from '../../domain/reportingSchema';

type Ports = { reportingGateway: ReportingGateway };

/** The current metrics and when they arrived. */
export type LoadCurrentMetrics = Message<'LoadCurrentMetrics', Promise<{ result: ReportingResult<MetricsCurrentResponse>; at: number }>>;
export const loadCurrentMetricsHandler: Handler<LoadCurrentMetrics, Ports> = async (_, { reportingGateway }) => ({ result: await reportingGateway.getMetricsCurrent(), at: Date.now() });

/** Series, current samples and headroom of one window. */
export type LoadInfraMetrics = Message<'LoadInfraMetrics', Promise<[ReportingResult<MetricsSeriesResponse>, ReportingResult<MetricsCurrentResponse>, ReportingResult<HeadroomResponse>]>> & { window: SeriesWindow };
export const loadInfraMetricsHandler: Handler<LoadInfraMetrics, Ports> = ({ window }, { reportingGateway }) =>
  Promise.all([reportingGateway.getMetricsSeries(window), reportingGateway.getMetricsCurrent(), reportingGateway.getHeadroom()]);
