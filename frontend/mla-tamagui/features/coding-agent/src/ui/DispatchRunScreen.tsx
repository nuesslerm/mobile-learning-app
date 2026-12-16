import { useCallback, useMemo } from 'react';
import { StyleSheet, View } from 'react-native';
import { buildDispatchRunFeed } from '../domain';
import { Text } from '@lib/skin/layout';
import { ScreenHeader, Spinner } from '@lib/skin/ui';

import { useDispatchRun } from '../state/useDispatchRuns';
import { ThreadFeed } from './feed/ThreadFeed';
import { useAgentNav } from '../state/agentNav';

const COST_FORMAT = new Intl.NumberFormat('en-US', {
  minimumFractionDigits: 4,
  maximumFractionDigits: 4,
});


function formatSubtitle(
  detail:
    | {
        status: 'running' | 'finished';
        tokens: { total: number; input: number; output: number } | null;
        cost: number | null;
        durationMs: number | null;
      }
    | undefined
): string {
  if (detail === undefined || detail.status !== 'finished') {
    return 'running';
  }
  const seconds = detail.durationMs !== null ? Math.round(detail.durationMs / 1000) : 0;
  const tokens = detail.tokens?.total ?? 0;
  const cost = detail.cost !== null ? `$${COST_FORMAT.format(detail.cost)}` : '$0.0000';
  return `${tokens} tokens · ${cost} · ${seconds}s`;
}

export type DispatchRunScreenProps = {
  runId: string;
};

export function DispatchRunScreen({
  runId,
}: DispatchRunScreenProps): React.ReactElement {
  const nav = useAgentNav();
  const { detail, status, error } = useDispatchRun(runId);

  const feedView = useMemo(() => {
    if (detail === undefined) {
      return { feed: [], reasoningByTurnId: new Map<string, string>() };
    }
    const built = buildDispatchRunFeed(detail);
    return {
      feed: built.feed,
      reasoningByTurnId: new Map<string, string>(
        Object.entries(built.reasoningByTurnId),
      ),
      streamingTurnId: built.streamingTurnId,
    };
  }, [detail]);

  const handleSetLiveFollowEvent = useCallback(() => {}, []);

  const title = detail?.model ?? 'Dispatch run';
  const subtitle = formatSubtitle(detail);

  return (
    <View style={styles.fill} testID="DispatchRunScreen">
      <ScreenHeader
        glass
        title={title}
        subtitle={subtitle}
        onBack={() => {
          nav.back();
        }}
        testID="DispatchRunHeader"
      />
      {status === 'loading' && detail === undefined ? (
        <View style={styles.centre} testID="DispatchRunLoading">
          <Spinner />
        </View>
      ) : status === 'error' && detail === undefined ? (
        <View style={[styles.centre, styles.padded]}>
          <Text testID="DispatchRunError">{error ?? 'Unknown error'}</Text>
        </View>
      ) : (
        <>
          <View style={styles.fill} testID="DispatchRunFeed">
            <ThreadFeed
              feed={feedView.feed}
              reasoningByTurnId={feedView.reasoningByTurnId}
              streamingTurnId={feedView.streamingTurnId}
              liveFollow
              setLiveFollowEvent={handleSetLiveFollowEvent}
            />
          </View>
        </>
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  centre: { flex: 1, alignItems: 'center', justifyContent: 'center' },
  padded: { padding: 24 },
});
