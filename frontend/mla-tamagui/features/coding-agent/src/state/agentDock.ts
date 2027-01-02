import { impactAsync, ImpactFeedbackStyle } from 'expo-haptics';
import { useSyncExternalStore } from 'react';
import { BackHandler, Platform } from 'react-native';

export interface AgentDockState {
  /** The agent layer is showing. */
  open: boolean;
  destination?: { thread: string; key: number };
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

let backSubscription: { remove: () => void } | null = null;

function show(open: boolean) {
  // a tick when the layer changes state, never on a repeated call
  if (open !== state.open) void impactAsync(ImpactFeedbackStyle.Light).catch(() => undefined);
  if (open && Platform.OS === 'android' && !backSubscription) {
    backSubscription = BackHandler.addEventListener('hardwareBackPress', () => {
      agentDock.close();
      return true;
    });
  }
  if (!open) {
    backSubscription?.remove();
    backSubscription = null;
  }
  set(open ? { open: true, opened: true } : { open: false });
}

/** Android Back closes the layer before the app: its listener lives exactly while the layer is open. */
const agentDock = {
  open: () => show(true),
  openThread: (thread: string) => {
    set({ destination: { thread, key: (state.destination?.key ?? 0) + 1 } });
    show(true);
  },
  close: () => show(false),
  toggle: () => show(!state.open),
  getState,
  reset: () => {
    show(false);
    set({ opened: false, destination: undefined });
  },
};

/** The agent layer, for a component; outside one the same name opens, closes and toggles it. */
export const useAgentDock = Object.assign((): AgentDockState => useSyncExternalStore(subscribe, getState, getState), agentDock);
