import { useOnUnmount } from '@lib/effects';
import { Logger } from '@lib/logging';
import { useRef, useState } from 'react';

import type { CheckoutBranches, CheckoutChanges } from '../domain/checkoutHistory';
import { useCodingAgent } from './useCases';
import type { Checkout } from './useCases/sourceControl';

type BranchPickerEvents = {
  onMoved: (changes: CheckoutChanges) => void;
  /** The switch ended, well or not, and the person is still here. */
  onSettled: () => void;
  onLeave: (branchMayHaveChanged: boolean) => void;
};

/** The branches of a checkout and moving it to one of them. Leaving while a move runs waits for it. */
export function useBranchPicker(checkout: Checkout, { onMoved, onSettled, onLeave }: BranchPickerEvents) {
  const { run } = useCodingAgent();
  const [open, setOpen] = useState(false);
  const [branches, setBranches] = useState<CheckoutBranches>();
  const [error, setError] = useState<string>();
  const [switchError, setSwitchError] = useState<string>();
  const [switching, setSwitching] = useState(false);
  const request = useRef<AbortController | undefined>(undefined);
  const mayHaveMoved = useRef(false);
  const switchPending = useRef(false);
  const leaveAfterSwitch = useRef(false);

  useOnUnmount(() => request.current?.abort());
  function leave() {
    if (switchPending.current) leaveAfterSwitch.current = true;
    else onLeave(mayHaveMoved.current);
  }
  function close() {
    request.current?.abort();
    setOpen(false);
  }
  async function show() {
    request.current?.abort();
    const controller = new AbortController();
    request.current = controller;
    setSwitchError(undefined);
    setError(undefined);
    setBranches(undefined);
    setOpen(true);
    try {
      const result = await run({ kind: 'ListBranches', ...checkout, signal: controller.signal });
      if (!controller.signal.aborted) setBranches(result);
    } catch {
      if (controller.signal.aborted) return;
      Logger.warn('coding_agent.checkout_branches_failed');
      setError('Could not load branches.');
    }
  }
  function settle() {
    switchPending.current = false;
    mayHaveMoved.current = true;
    if (leaveAfterSwitch.current) {
      onLeave(true);
      return;
    }
    setSwitching(false);
    onSettled();
  }
  async function select(branch: string) {
    if (switchPending.current) return;
    close();
    if (branch === branches?.current) return;
    const controller = new AbortController();
    request.current = controller;
    switchPending.current = true;
    setSwitching(true);
    try {
      const moved = await run({ kind: 'SwitchBranch', ...checkout, branch, signal: controller.signal });
      if (!controller.signal.aborted) onMoved({ ...moved, comparison: null });
    } catch (cause) {
      if (!controller.signal.aborted) {
        Logger.warn('coding_agent.switch_checkout_branch_failed');
        setSwitchError(cause instanceof Error ? cause.message : 'Could not switch branch.');
      }
    } finally {
      if (!controller.signal.aborted) settle();
    }
  }
  return {
    leave,
    switching,
    switchError,
    clearSwitchError: () => setSwitchError(undefined),
    show: () => void show(),
    picker: open
      ? {
          branches: branches?.branches,
          current: branches?.current,
          truncated: branches?.truncated,
          error,
          retry: () => void show(),
          close,
          select: (name: string) => void select(name),
        }
      : undefined,
  };
}
