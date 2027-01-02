export type AgentParams = Record<string, string | undefined>;

export const AGENT_HOME = '/coding-agent';

const STATIC_SEGMENTS = new Set(['settings', 'native-chat-settings', 'about', 'appearance-settings', 'notifications', 'troubleshoot', 'source-control', 'runs']);

export function parseAgentPath(path: string): { pathname: string; params: AgentParams } {
  const [pathname = '', query = ''] = path.split('?');
  const params: AgentParams = {};
  const [, , first, second] = pathname.split('/');
  if (first === 'runs' && second) params.runId = decodeURIComponent(second);
  else if (first && !STATIC_SEGMENTS.has(first)) params.threadId = decodeURIComponent(first);
  for (const pair of query.split('&')) {
    if (!pair) continue;
    const [key = '', value = ''] = pair.split('=');
    params[decodeURIComponent(key)] = decodeURIComponent(value);
  }
  return { pathname, params };
}
