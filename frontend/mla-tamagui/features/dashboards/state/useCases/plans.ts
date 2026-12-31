import type { Handler, Message } from '@lib/use-case';

import type { ReportingGateway, ReportingResult } from '../../domain/ports';
import type { PlanDetail, PlansResponse } from '../../domain/reportingSchema';

type Ports = { reportingGateway: ReportingGateway };

export type LoadPlans = Message<'LoadPlans', Promise<ReportingResult<PlansResponse>>>;
export const loadPlansHandler: Handler<LoadPlans, Ports> = (_, { reportingGateway }) => reportingGateway.getPlans();

export type LoadPlanDetail = Message<'LoadPlanDetail', Promise<ReportingResult<PlanDetail>>> & { slug: string };
export const loadPlanDetailHandler: Handler<LoadPlanDetail, Ports> = ({ slug }, { reportingGateway }) => reportingGateway.getPlanDetail(slug);
