import { Text } from '@lib/skin/layout';
import { Button, ScreenHeader, Spinner } from '@lib/skin/ui';
import { useAgentNav, useAgentParams } from '../state/agentNav';
import { View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import { chatRoute } from '../domain/workspaceCatalog';
import { useChatCheckout } from '../state/sourceControlQueries';
import { useCodingAgentPorts } from '../state/ports';
import { T3SourceControl } from './T3SourceControl';

export function ChatSourceControl() {
  const { t3Mobile: api } = useCodingAgentPorts();
  const nav = useAgentNav();
  const { thread, checkoutId } = useAgentParams();
  const { target, error, reload } = useChatCheckout(api, thread, checkoutId);
  function back() {
    if (nav.canGoBack()) nav.back();
    else
      nav.replace(
        thread
          ? chatRoute(thread, target?.row.name, checkoutId)
          : '/coding-agent'
      );
  }
  if (api && target)
    return (
      <T3SourceControl
        api={api}
        pair={target.pair}
        checkout={target.row}
        backLabel="Back to chat"
        onBack={back}
      />
    );
  return (
    <SafeAreaView style={{ flex: 1 }}>
      <ScreenHeader
        testID="ChatSourceControlHeader"
        title="Source Control"
        onBack={back}
      />
      {error ? (
        <>
          <View role="alert">
            <Text>{error}</Text>
          </View>
          <Button label="Try again" onPress={() => { if (api && (thread || checkoutId)) void reload(); }} />
        </>
      ) : (
        <Spinner accessibilityLabel="Loading checkout" />
      )}
    </SafeAreaView>
  );
}
