import { DependencyOverridesProvider, type FeatureScenarios } from '@lib/app-di';
import { useGlobalSearchParams, usePathname } from 'expo-router';
import { useMemo, useState, type ReactNode } from 'react';
import { StyleSheet, View } from 'react-native';

import { useHydrated } from '../useHydrated';
import { codingAgentScenarios } from '@feature/coding-agent/testing/scenarios';
import { dashboardsScenarios } from '@/features/dashboards/testing/scenarios';
import { leetCodeScenarios } from '@/features/leetcode/testing/scenarios';
import { tamilWritingScenarios } from '@/features/tamil-writing/testing/scenarios';

/** By the feature's folder, which is the first half of a scenario's name: `dashboards.unreachable`. */
const FEATURES: Readonly<Record<string, FeatureScenarios>> = {
  'coding-agent': codingAgentScenarios,
  dashboards: dashboardsScenarios,
  leetcode: leetCodeScenarios,
  'tamil-writing': tamilWritingScenarios,
};

const READY = 'ready';

/** Every feature's ports for a launch: the named scenario for its own feature, `ready` for the others. */
function portsFor(launch: string): Record<string, object> {
  const [feature = '', name = ''] = launch.split('.');
  const picked = FEATURES[feature]?.named(name);
  if (launch !== READY && !picked) throw new Error(`No feature has a scenario ${launch}`);
  return Object.fromEntries(Object.entries(FEATURES).map(([folder, { key, ready }]) =>
    [key, folder === feature && picked ? picked() : ready()]));
}

/** Says something to `wf ui` that a person does not see. */
function Marker({ testID, says }: { testID: string; says: string }) {
  return <View testID={testID} accessible accessibilityLabel={says} style={styles.marker} />;
}

/** A fixture build runs on scenarios and never on the network. `?scenario=` names one, which stays until another is named. */
export function FixtureLaunch({ children }: { children: ReactNode }) {
  const { scenario } = useGlobalSearchParams<{ scenario?: string }>();
  const path = usePathname();
  const [launch, setLaunch] = useState(scenario ?? READY);
  if (scenario !== undefined && scenario !== launch) setLaunch(scenario);
  const ports = useMemo(() => portsFor(launch), [launch]);
  // The prerendered page knows no address, and hydrating it would keep what it says of another scenario.
  const hydrated = useHydrated();
  if (!hydrated) return null;
  return (
    <DependencyOverridesProvider overrides={ports}>
      {children}
      <Marker testID="fuzzer-fixture-route" says={path} />
      <Marker testID="fuzzer-fixture-scenario" says={launch} />
    </DependencyOverridesProvider>
  );
}

const styles = StyleSheet.create({
  marker: { position: 'absolute', width: 1, height: 1, pointerEvents: 'none' },
});
