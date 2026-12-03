import { HomeSurface, HomeTabBar, HomeTabHeader } from '@lib/skin/ui';
import type { HomeTabId } from '@lib/skin';
import { useCallback, useRef, type ReactNode } from 'react';
import { BackHandler, Platform, StyleSheet, View } from 'react-native';
import { SafeAreaView, useSafeAreaInsets } from 'react-native-safe-area-context';

import { useHomeNavigation } from '../state/useHomeNavigation';
import type { Pairing } from '../domain/mobile';
import type { T3MobilePort } from '../domain/t3Mobile';
import { OrcaAgentsTab } from './home/OrcaAgentsTab';
import { OrcaAutomationsTab } from './home/OrcaAutomationsTab';
import { router } from 'expo-router';
import { OrcaBotsTab } from './home/OrcaBotsTab';
import { OrcaUsageTab } from './home/OrcaUsageTab';

export function OrcaHome({ feed, computer, api, pair }: { feed: ReactNode; computer: string | null | undefined; api?: T3MobilePort; pair?: Pairing }) {
  const { bottom } = useSafeAreaInsets();
  const { entries, active, visited, select } = useHomeNavigation();

  const androidBack = useRef<ReturnType<typeof BackHandler.addEventListener> | null>(null);
  const removeAndroidBack = useCallback(() => {
    androidBack.current?.remove();
    androidBack.current = null;
  }, []);
  const bindHome = useCallback((view: React.ComponentRef<typeof SafeAreaView> | null) => {
    if (!view) removeAndroidBack();
  }, [removeAndroidBack]);
  const selectTab = useCallback((next: HomeTabId) => {
    select(next);
    if (next === 'feed') {
      removeAndroidBack();
    } else if (Platform.OS === 'android' && !androidBack.current) {
      androidBack.current = BackHandler.addEventListener('hardwareBackPress', () => {
        select('feed');
        removeAndroidBack();
        return true;
      });
    }
  }, [removeAndroidBack, select]);

  return (
    <HomeSurface><SafeAreaView ref={bindHome} style={styles.screen} edges={['top']} testID="OrcaHome">
      {entries.map((entry) =>
        visited.has(entry.id) ? (
          <View
            key={entry.id}
            style={entry.id === active ? styles.fill : styles.hidden}
          >
            {entry.id === 'feed' ? (
              <>
                <HomeTabHeader title="Feed" actions={[{
                  id: 'settings', icon: 'settings', accessibilityLabel: 'Settings',
                  onPress: () => router.push('/coding-agent/settings'),
                }]} />
                {feed}
              </>
            ) : entry.id === 'bots' ? (
              <OrcaBotsTab computer={computer} />
            ) : entry.id === 'agents' ? (
              <OrcaAgentsTab active={active === entry.id} api={api} pair={pair} computer={computer} />
            ) : entry.id === 'usage' ? (
              <OrcaUsageTab />
            ) : (
              <OrcaAutomationsTab />
            )}
          </View>
        ) : null
      )}
      <HomeTabBar
        tabs={entries.map((entry) => ({ id: entry.id, label: entry.label }))}
        active={active}
        bottomInset={bottom}
        onSelect={selectTab}
      />
    </SafeAreaView></HomeSurface>
  );
}

const styles = StyleSheet.create({
  screen: { flex: 1 },
  fill: { flex: 1 },
  hidden: { display: 'none' },
});
