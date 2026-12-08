import { useMemoryAgentNav } from '../../state/agentNav';
import { ChatSourceControl } from '../ChatSourceControl';
import { DispatchRunScreen } from '../DispatchRunScreen';
import { OrcaSettingsTab } from '../home/OrcaSettingsTab';
import { AboutSettingsScreen } from '../settings/AboutSettingsScreen';
import { AppearanceSettingsScreen } from '../settings/AppearanceSettingsScreen';
import { ChatUiSettingsScreen } from '../settings/ChatUiSettingsScreen';
import { NotificationsSettingsScreen } from '../settings/NotificationsSettingsScreen';
import { TroubleshootSettingsScreen } from '../settings/TroubleshootSettingsScreen';
import { T3MobileScreen } from '../T3MobileScreen';
import { ThreadSettingsOverlay } from '../ThreadSettingsOverlay';

const STATIC_SCREENS: Record<string, () => React.ReactElement> = {
  '/coding-agent/settings': () => <OrcaSettingsTab />,
  '/coding-agent/native-chat-settings': () => <ChatUiSettingsScreen />,
  '/coding-agent/about': () => <AboutSettingsScreen />,
  '/coding-agent/appearance-settings': () => <AppearanceSettingsScreen />,
  '/coding-agent/notifications': () => <NotificationsSettingsScreen />,
  '/coding-agent/troubleshoot': () => <TroubleshootSettingsScreen />,
  '/coding-agent/source-control': () => <ChatSourceControl />,
};

/** The screens of the agent UI, picked by the dock's own path instead of the app's router. */
export function AgentRoutes() {
  const nav = useMemoryAgentNav();
  if (!nav) return null;
  const { path, params } = nav;
  const fixed = STATIC_SCREENS[path];
  if (fixed) return fixed();
  if (path.startsWith('/coding-agent/runs/') && params.runId) return <DispatchRunScreen runId={params.runId} />;
  if (path.endsWith('/settings') && params.threadId) return <ThreadSettingsOverlay />;
  return <T3MobileScreen threadId={params.threadId} />;
}
