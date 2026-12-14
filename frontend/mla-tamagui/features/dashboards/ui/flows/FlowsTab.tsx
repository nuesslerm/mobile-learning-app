import { Logger } from '@lib/logging';
import { Stack } from '@lib/skin/layout';
import { Button, Spinner, Text } from '@lib/skin/ui';
import { useState } from 'react';
import { Linking, Platform, StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { WebView } from 'react-native-webview';

const FLOW_DASHBOARD_URL = 'https://nuesslerm.github.io/mobile-learning-app/dfs-crawl/';
const FLOW_DASHBOARD_SOURCE = { uri: FLOW_DASHBOARD_URL };

function openDashboard() {
  void Linking.openURL(FLOW_DASHBOARD_URL).catch(() => {
    Logger.warn('dashboards.flows.open_browser_failed');
  });
}

export function FlowsTab({ active }: { active: boolean }) {
  const { bottom } = useSafeAreaInsets();
  const [unavailable, setUnavailable] = useState(false);

  function showUnavailable() {
    Logger.warn('dashboards.flows.load_failed');
    setUnavailable(true);
  }

  return (
    <View style={[styles.container, { paddingBottom: bottom, display: active ? 'flex' : 'none' }]} testID="DashboardsFlows">
      {Platform.OS === 'web' ? (
        <iframe
          title="App flow dashboard"
          src={FLOW_DASHBOARD_URL}
          sandbox="allow-scripts allow-same-origin"
          style={{ border: 0, display: 'block', width: '100%', height: '100%' }}
        />
      ) : unavailable ? (
        <Stack fill align="center" distribute="center" gap="md" padding="lg" testID="DashboardsFlows-Unavailable">
          <Text>The flow dashboard couldn’t load.</Text>
          <Button label="Retry" onPress={() => setUnavailable(false)} testID="DashboardsFlows-Retry" />
          <Button label="Open in browser" onPress={openDashboard} testID="DashboardsFlows-OpenBrowser" />
        </Stack>
      ) : (
        <WebView
          source={FLOW_DASHBOARD_SOURCE}
          testID="DashboardsFlows-WebView"
          accessibilityLabel="App flow dashboard"
          originWhitelist={['*']}
          onShouldStartLoadWithRequest={({ url }) => url.startsWith(FLOW_DASHBOARD_URL)}
          onError={showUnavailable}
          onHttpError={({ nativeEvent }) => {
            if (nativeEvent.url === FLOW_DASHBOARD_URL) showUnavailable();
          }}
          startInLoadingState
          renderLoading={() => (
            <Stack fill align="center" distribute="center">
              <Spinner />
            </Stack>
          )}
        />
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  container: { flex: 1, minHeight: 0 },
});
