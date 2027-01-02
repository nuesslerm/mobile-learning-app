import type { CiReportDocument, CiRunIndex, CiRunPage } from '@db/ci-store';
import type { Handler, Message } from '@lib/use-case';

import type { CacheCosts } from '../../domain/ci/costs';
import type { CiGateway, ReportingResult } from '../../domain/ports';

type Ports = { ciGateway: CiGateway };

export type LoadCiReport = Message<'LoadCiReport', Promise<ReportingResult<CiReportDocument>>>;
export const loadCiReportHandler: Handler<LoadCiReport, Ports> = (_, { ciGateway }) => ciGateway.getCiReport();

export type LoadRunIndex = Message<'LoadRunIndex', Promise<ReportingResult<CiRunIndex>>>;
export const loadRunIndexHandler: Handler<LoadRunIndex, Ports> = (_, { ciGateway }) => ciGateway.getRunIndex();

export type LoadRunPage = Message<'LoadRunPage', Promise<ReportingResult<CiRunPage>>> & { runId: string };
export const loadRunPageHandler: Handler<LoadRunPage, Ports> = ({ runId }, { ciGateway }) => ciGateway.getRunPage(runId);

export type LoadCacheCosts = Message<'LoadCacheCosts', Promise<ReportingResult<CacheCosts>>>;
export const loadCacheCostsHandler: Handler<LoadCacheCosts, Ports> = (_, { ciGateway }) => ciGateway.getCosts();

/** The address of the page that holds a run's logs. */
export type LocateRunLogs = Message<'LocateRunLogs', string> & { runId: string };
export const locateRunLogsHandler: Handler<LocateRunLogs, Ports> = ({ runId }, { ciGateway }) => ciGateway.runLogsUrl(runId);
