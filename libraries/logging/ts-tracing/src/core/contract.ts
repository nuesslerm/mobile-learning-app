export const LLM_CHAT = 'llm.chat';
export const UI_FCP = 'ui.fcp';
export const UI_LCP = 'ui.lcp';

export const ATTR = {
  inferenceKind: 'openinference.span.kind',
  model: 'llm.model_name',
  useCase: 'app.use_case',
  outcome: 'app.outcome',
  dbStore: 'db.store',
  dbOperation: 'db.operation',
  httpMethod: 'http.request.method',
  httpRoute: 'http.route',
  screen: 'screen',
  route: 'route',
  appVersion: 'app.version',
  updateGroup: 'update.group',
} as const;

export const appSpan = (useCase: string): string => `app.${useCase}`;
export const dbSpan = (store: string, op: string): string => `db.${store}.${op}`;
export const httpClientSpan = (method: string, route: string): string => `http.client ${method} ${route}`;
export const httpServerSpan = (method: string, route: string): string => `http.server ${method} ${route}`;
