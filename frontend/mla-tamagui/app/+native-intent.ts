import { appConfig } from '@lib/app-config';
import { captureRunId } from '@lib/app-platform';

import { isBareLaunch } from '../lib/launch';

// `wf ship eas --initial-route <route>` bakes the route into appConfig; a cold start without a deep link opens it.
export function redirectSystemPath({ path, initial }: { path: string; initial: boolean }): string {
  if (initial) captureRunId(path);
  const route = appConfig.initialRoute;
  return initial && route && route !== '/' && isBareLaunch(path) ? route : path;
}
