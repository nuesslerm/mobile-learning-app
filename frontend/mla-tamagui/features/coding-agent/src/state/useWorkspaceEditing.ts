import { useOnUnmount } from '@lib/effects';
import { Logger } from '@lib/logging';
import { useRef, useState } from 'react';

import type { Pairing } from '../domain/mobile';
import { resolveWorkspaceStatus, type CheckoutEdit, type CheckoutRow, type WorkspaceStatus } from '../domain/workspaceCatalog';
import { useCodingAgent } from './useCases';

type StatusPicker = { choices?: WorkspaceStatus[]; selected?: string; failed: boolean };

/** The workspace whose actions are open, the statuses it can take, and saving one change of it at a time. */
export function useWorkspaceEditing(pair: Pairing, { onSave, onSaved, onStatuses }: {
  onSave: () => void;
  onSaved: (row: CheckoutRow) => void;
  onStatuses: (statuses: WorkspaceStatus[]) => void;
}) {
  const { run } = useCodingAgent();
  const [row, setRow] = useState<CheckoutRow>();
  const [error, setError] = useState('');
  const [saving, setSaving] = useState(false);
  const [statusPicker, setStatusPicker] = useState<StatusPicker>();
  const pending = useRef(false);
  const request = useRef<AbortController | undefined>(undefined);
  const stop = () => request.current?.abort();
  useOnUnmount(stop);

  async function openStatuses() {
    if (!row) return;
    request.current?.abort();
    const { signal } = (request.current = new AbortController());
    setStatusPicker({ failed: false });
    setError('');
    try {
      const choices = await run({ kind: 'ListWorkspaceStatuses', pair, signal });
      if (signal.aborted) return;
      onStatuses(choices);
      setStatusPicker({ choices, selected: resolveWorkspaceStatus(choices, row.workspaceStatus)?.id, failed: false });
    } catch (cause) {
      if (signal.aborted) return;
      Logger.withError(cause).warn('coding_agent.t3.workspace_statuses_failed');
      setStatusPicker({ failed: true });
    }
  }
  async function save(edit: CheckoutEdit) {
    if (!row || pending.current) return;
    onSave();
    pending.current = true;
    setSaving(true);
    setError('');
    try {
      onSaved(await run({ kind: 'EditWorkspace', pair, checkoutId: row.id, edit }));
      setRow(undefined);
    } catch {
      Logger.warn('coding_agent.t3.workspace_edit_failed');
      setError('Could not save the change. Try again.');
    } finally {
      pending.current = false;
      setSaving(false);
    }
  }
  return {
    row,
    error,
    saving,
    statusPicker,
    start(next: CheckoutRow | undefined) {
      setError('');
      stop();
      setStatusPicker(undefined);
      setRow(next);
    },
    leave: () => setRow(undefined),
    close() {
      if (pending.current) return;
      stop();
      setRow(undefined);
    },
    openStatuses: () => void openStatuses(),
    edit: (edit: CheckoutEdit) => void save(edit),
  };
}
