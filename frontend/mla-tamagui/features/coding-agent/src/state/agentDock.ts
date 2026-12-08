import { useSyncExternalStore } from 'react';

export interface AgentDockState {
  /** The agent layer is showing. */
  open: boolean;
  /** It has been opened once, so its screens are mounted and stay mounted to keep their state. */
  opened: boolean;
}

let state: AgentDockState = { open: false, opened: false };
const listeners = new Set<() => void>();

function set(next: Partial<AgentDockState>) {
  state = { ...state, ...next };
  listeners.forEach((listener) => listener());
}

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};
const getState = () => state;

export const agentDock = {
  open: () => set({ open: true, opened: true }),
  close: () => set({ open: false }),
  toggle: () => set({ open: !state.open, opened: true }),
  getState,
  reset: () => set({ open: false, opened: false }),
};

export function useAgentDock(): AgentDockState {
  return useSyncExternalStore(subscribe, getState, getState);
}
