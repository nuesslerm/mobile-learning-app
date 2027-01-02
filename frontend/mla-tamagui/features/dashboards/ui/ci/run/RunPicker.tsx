import type { CiRunHead } from '@db/ci-store';
import { Logger } from '@lib/logging';
import { useSkinTheme } from '@lib/skin';
import { Row, Stack, Text } from '@lib/skin/layout';
import { IconButton } from '@lib/skin/ui';
import { Pressable, View } from 'react-native';

import { STATUS_WORDS, statusOf } from '../../../domain/ci/runAnswers';
import { formatDuration } from '../../../domain/figures';
import { formatStamp } from '../../../domain/timeWindow';

const HEIGHT = 40;

/** The newest runs as bars, oldest at the left and as tall as they took; one of them is open. */
export function RunPicker({ runs, picked, onPick, most }: { runs: readonly CiRunHead[]; picked: string; onPick: (runId: string) => void; most: number }) {
  const { colors } = useSkinTheme();
  const shown = runs.slice(0, most).reverse();
  const tallest = Math.max(1, ...shown.map((run) => run.wallS));
  const at = shown.findIndex((run) => run.runId === picked);
  const pick = (run: CiRunHead | undefined) => {
    if (!run) return;
    Logger.info('dashboards.ci.run_picked', { runId: run.runId });
    onPick(run.runId);
  };
  const colorOf = { success: colors.statusGreen, failure: colors.statusRed, cancelled: colors.textMuted };
  return (
    <Stack gap="xs" testID="RunPicker">
      <Row gap="sm" align="center">
        <Text variant="muted" caps grow>{`Last ${shown.length} runs, by how long they took`}</Text>
        <IconButton icon="chevron-left" size="sm" variant="ghost" accessibilityLabel="The run before" disabled={at <= 0} onPress={() => pick(shown[at - 1])} testID="RunPicker-Before" />
        <IconButton icon="chevron-right" size="sm" variant="ghost" accessibilityLabel="The run after" disabled={at === shown.length - 1} onPress={() => pick(shown[at + 1])} testID="RunPicker-After" />
      </Row>
      <View style={{ flexDirection: 'row', height: HEIGHT, borderBottomWidth: 1, borderBottomColor: colors.borderSubtle }}>
        {shown.map((run) => {
          const open = run.runId === picked;
          const status = statusOf(run);
          return (
            <Pressable
              key={run.runId}
              accessibilityRole="button"
              accessibilityLabel={`${STATUS_WORDS[status]} in ${formatDuration(run.wallS)}, ${formatStamp(run.startedAt)}: ${run.title}`}
              aria-selected={open}
              onPress={() => pick(run)}
              testID={`RunPicker-${run.runId}`}
              style={{ flex: 1, maxWidth: 28, height: '100%', justifyContent: 'flex-end', paddingHorizontal: 1, borderTopLeftRadius: 4, borderTopRightRadius: 4, backgroundColor: open ? colors.fillStrong : 'transparent' }}
            >
              <View style={{ height: `${10 + (run.wallS / tallest) * 85}%`, borderTopLeftRadius: 2, borderTopRightRadius: 2, backgroundColor: colorOf[status], opacity: open ? 1 : 0.55 }} />
            </Pressable>
          );
        })}
      </View>
    </Stack>
  );
}
