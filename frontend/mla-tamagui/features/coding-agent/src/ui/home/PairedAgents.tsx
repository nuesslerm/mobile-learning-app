import type { HomeAgentSectionProps } from '@lib/skin';
import { HomeAgentSection, HomeEmptyState } from '@lib/skin/ui';
import { Logger } from '@lib/logging';
import { useFocusEffect } from 'expo-router';
import { useCallback, useRef, useState } from 'react';
import type { Pairing } from '../../domain/mobile';
import type { T3MobilePort } from '../../domain/t3Mobile';
import { chatRoute } from '../../domain/workspaceCatalog';
import { useDesktopAgents } from '../../state/sessionQueries';
import { useRouteFocus } from '../../state/useRouteFocus';
import { useAgentNav } from '../../state/agentNav';

const statusRank = {
  waiting: 0,
  blocked: 1,
  failed: 2,
  working: 3,
  interrupted: 4,
  done: 5,
};
const statusGroup = {
  waiting: 'Needs you',
  blocked: 'Needs you',
  failed: 'Needs you',
  working: 'Working',
  interrupted: 'Done',
  done: 'Done',
};

function age(time: number, now: number) {
  if (!time) return '';
  const minutes = Math.max(0, Math.floor((now - time) / 60000));
  if (!minutes) return 'just now';
  if (minutes < 60) return minutes + 'm';
  if (minutes < 1440) return Math.floor(minutes / 60) + 'h';
  return Math.floor(minutes / 1440) + 'd';
}

type AgentCatalog = NonNullable<ReturnType<typeof useDesktopAgents>['data']>;
type Rows = HomeAgentSectionProps['rows'];
type Agent = AgentCatalog['agents'][number];
type Shown = { computer?: string | null; query: string; unreadOnly: boolean; groupBy: string };

function groupOf(agent: Agent, place: string, { repo }: AgentCatalog, { groupBy, computer }: Shown): string {
  switch (groupBy) {
    case 'Status':
      return statusGroup[agent.status];
    case 'Workspace':
      return place;
    case 'Project':
      return repo;
    case 'Desktop':
      return computer || repo;
  }
  return 'Other';
}

const byUrgency = (a: Agent, b: Agent) => statusRank[a.status] - statusRank[b.status] || b.updatedAt - a.updatedAt;

/** The agents the filters leave, under the heading each belongs to. */
function agentSections(catalog: AgentCatalog, shown: Shown, now: number): Map<string, Rows> {
  const sections = new Map<string, Rows>();
  const needle = shown.query.toLowerCase();
  const matches = (texts: string[]) => !needle || texts.some((text) => text.toLowerCase().includes(needle));
  for (const agent of shown.groupBy === 'Status' ? [...catalog.agents].sort(byUrgency) : catalog.agents) {
    const place = catalog.checkouts[agent.workspace]?.name;
    if (!place || (shown.unreadOnly && !agent.unread) || !matches([agent.title, place, catalog.repo, shown.computer ?? ''])) continue;
    const group = groupOf(agent, place, catalog, shown);
    const row = { id: agent.threadId, title: agent.title, place, unread: agent.unread, status: agent.status, age: age(agent.updatedAt, now) };
    sections.set(group, [...(sections.get(group) ?? []), row]);
  }
  return sections;
}

export function PairedAgents({
  api,
  pair,
  computer,
  active,
  query,
  unreadOnly,
  groupBy,
}: {
  api: T3MobilePort;
  pair: Pairing;
  computer?: string | null;
  active: boolean;
  query: string;
  unreadOnly: boolean;
  groupBy: string;
}) {
  const nav = useAgentNav();
  const focused = useRouteFocus();
  const result = useDesktopAgents(api, pair, focused && active);
  const catalog = result.data;
  const [actionError, setError] = useState('');
  const error = actionError || (result.isError && !result.isFetching ? 'Could not load agents from this desktop.' : '');
  const selection = useRef<AbortController | undefined>(undefined);
  useFocusEffect(useCallback(() => () => selection.current?.abort(), [active, api, pair]));

  const open = async (id: string) => {
    const row = catalog?.agents.find((agent) => agent.threadId === id);
    const place = row && catalog?.checkouts[row.workspace];
    if (!place) return;
    selection.current?.abort();
    const controller = new AbortController();
    selection.current = controller;
    setError('');
    try {
      const sessions = await api.checkoutSessions(
        pair,
        place.id,
        controller.signal
      );
      if (controller.signal.aborted) return;
      const target =
        sessions.sessions.find((session) => session.id === id)?.id ??
        sessions.active;
      if (target) nav.push(chatRoute(target, place.name, place.id));
      else setError('No saved chat is available in this checkout.');
    } catch {
      if (!controller.signal.aborted) {
        Logger.warn('coding_agent.t3.agent_open_failed');
        setError('Could not open this agent.');
      }
    }
  };

  if (!catalog)
    return <HomeEmptyState icon="agents" title={error || 'Loading agents…'} />;
  const sections = agentSections(catalog, { computer, query, unreadOnly, groupBy }, Date.now());
  return (
    <>
      {error && <HomeEmptyState icon="agents" title={error} />}
      {sections.size ? (
        [...sections].map(([title, group]) => (
          <HomeAgentSection
            key={title}
            title={title}
            rows={group}
            onSelect={(id) => void open(id)}
          />
        ))
      ) : (
        <HomeEmptyState
          icon="agents"
          title={
            query ? 'No agents match “' + query + '”' : 'No agents running'
          }
          message={
            query
              ? undefined
              : 'Start an agent in any workspace and it shows up here.'
          }
          iconSize={30}
          titleSize={16}
          bodySize={14}
        />
      )}
    </>
  );
}
