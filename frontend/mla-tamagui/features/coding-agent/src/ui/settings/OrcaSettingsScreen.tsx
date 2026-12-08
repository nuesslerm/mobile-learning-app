// The frame the coding agent's settings screens share: the skin's settings screen, with its way back.

import { HomeSettingsScreen } from '@lib/skin/ui';
import type { ReactNode } from 'react';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { useAgentNav } from '../../state/agentNav';

export function OrcaSettingsScreen(props: { title: string; children: ReactNode }) {
  const nav = useAgentNav();
  const { top } = useSafeAreaInsets();
  return (
    <HomeSettingsScreen title={props.title} topInset={top} onBack={() => nav.canGoBack() ? nav.back() : nav.replace('/coding-agent')}>
      {props.children}
    </HomeSettingsScreen>
  );
}
