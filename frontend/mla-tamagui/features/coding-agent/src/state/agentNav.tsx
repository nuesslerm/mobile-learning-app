import { router, useLocalSearchParams } from 'expo-router';
import { createContext, useContext, useMemo, useState, type ReactNode } from 'react';

import { AGENT_HOME, parseAgentPath, type AgentParams } from '../domain/agentPath';

/** Where the agent UI goes next: the app's router on a route, a stack of its own inside the dock. */
export interface AgentNav {
  push(path: string): void;
  replace(path: string): void;
  back(): void;
  canGoBack(): boolean;
}

export interface MemoryAgentNav extends AgentNav {
  path: string;
  params: AgentParams;
  /** The dock is open, so the screens in it count as focused. */
  focused: boolean;
}

const MemoryNavContext = createContext<MemoryAgentNav | undefined>(undefined);

const expoRouterNav: AgentNav = {
  push: (path) => router.push(path as never),
  replace: (path) => router.replace(path as never),
  back: () => router.back(),
  canGoBack: () => router.canGoBack(),
};

export function useAgentNav(): AgentNav {
  return useContext(MemoryNavContext) ?? expoRouterNav;
}

/** The params of the current agent screen, whichever navigation it runs in. */
export function useAgentParams(): AgentParams {
  const memory = useContext(MemoryNavContext);
  const local = useLocalSearchParams();
  return memory?.params ?? (local as AgentParams);
}

export function useMemoryAgentNav(): MemoryAgentNav | undefined {
  return useContext(MemoryNavContext);
}

export function useAgentFocusOverride(): boolean | undefined {
  const memory = useContext(MemoryNavContext);
  return memory ? memory.focused : undefined;
}

export function MemoryAgentNavProvider({ focused, children, thread }: { focused: boolean; children: ReactNode; thread?: string }) {
  const [stack, setStack] = useState<string[]>(() => thread ? [AGENT_HOME, AGENT_HOME + '/' + encodeURIComponent(thread)] : [AGENT_HOME]);
  const nav = useMemo<MemoryAgentNav>(() => {
    const path = stack[stack.length - 1] ?? AGENT_HOME;
    const { pathname, params } = parseAgentPath(path);
    return {
      path: pathname,
      params,
      focused,
      push: (next) => setStack((current) => [...current, next]),
      replace: (next) => setStack((current) => [...current.slice(0, -1), next]),
      back: () => setStack((current) => (current.length > 1 ? current.slice(0, -1) : current)),
      canGoBack: () => stack.length > 1,
    };
  }, [stack, focused]);
  return <MemoryNavContext.Provider value={nav}>{children}</MemoryNavContext.Provider>;
}
