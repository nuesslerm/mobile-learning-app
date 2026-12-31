import type { PerfReportDocument } from '@db/perf-store';
import type { Handler, Message } from '@lib/use-case';

import type { PerfGateway, ReportingResult } from '../../domain/ports';

export type LoadPerfReport = Message<'LoadPerfReport', Promise<ReportingResult<PerfReportDocument>>>;
export const loadPerfReportHandler: Handler<LoadPerfReport, { perfGateway: PerfGateway }> = (_, { perfGateway }) => perfGateway.getPerfReport();
