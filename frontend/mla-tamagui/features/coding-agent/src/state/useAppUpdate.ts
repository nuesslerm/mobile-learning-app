// features/coding-agent/src/state/useAppUpdate.ts
//
// The app's update channel, as the settings menu shows it: what the last
// check found, when it ran, and the two actions the user can take.
//
// Nothing here runs on its own: a check starts when the user asks for one,
// and an update is fetched only when the user asks for that.

import { Logger } from '@lib/logging';
import { useCallback, useState } from 'react';

import type { AppUpdateCheck } from '../domain/ports';
import { useLastUpdateCheck } from './devicePreferenceQueries';
import { useCodingAgent } from './useCases';

export type AppUpdateStatus =
  | 'idle'
  | 'checking'
  | 'available'
  | 'up-to-date'
  | 'failed';

export interface AppUpdateState {
  status: AppUpdateStatus;
  /** The update a check found, or null when there is none. */
  availableUpdateId: string | null;
  /** When the user last asked for a check, or null when never. */
  lastCheckedAt: number | null;
  /** The user asked for a check. */
  check: () => void;
  /** The user asked for the update to be applied. */
  install: () => void;
}

export function useAppUpdate(): AppUpdateState {
  const { run } = useCodingAgent();
  const [status, setStatus] = useState<AppUpdateStatus>('idle');
  const [availableUpdateId, setAvailableUpdateId] = useState<string | null>(null);
  const { preference: lastCheckedAt, select: recordCheckAt } = useLastUpdateCheck();

  const check = useCallback(() => {
    setStatus('checking');
    void run({ kind: 'CheckForUpdate' }).then((outcome: AppUpdateCheck) => {
      const checkedAt = Date.now();
      recordCheckAt(checkedAt);
      if (outcome.status === 'available') {
        setAvailableUpdateId(outcome.updateId);
        setStatus('available');
        return;
      }
      setAvailableUpdateId(null);
      setStatus(outcome.status === 'up-to-date' ? 'up-to-date' : 'failed');
    }).catch((error) => {
      Logger.withError(error).warn('coding-agent.settings.update_check_failed');
      setAvailableUpdateId(null);
      setStatus('failed');
    });
  }, [run, recordCheckAt]);

  const install = useCallback(() => {
    if (!availableUpdateId) {
      return;
    }
    setStatus('checking');
    void run({ kind: 'InstallUpdate', updateId: availableUpdateId }).catch((error) => {
      Logger.withError(error).warn('coding-agent.settings.update_install_failed');
      setStatus('failed');
    });
  }, [run, availableUpdateId]);

  return { status, availableUpdateId, lastCheckedAt, check, install };
}
