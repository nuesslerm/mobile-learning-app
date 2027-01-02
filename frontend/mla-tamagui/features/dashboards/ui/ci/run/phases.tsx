import type { CiPhase } from '@db/ci-store';
import { useSkinTheme } from '@lib/skin';
import { Row, Text } from '@lib/skin/layout';
import { View } from 'react-native';

import type { Placed } from '../../../domain/ci/runTimeline';

// three hues that stay apart for colour-blind readers in both schemes; what is not work is grey
const HUES = {
  light: { setup: '#f47230', build: '#00b894', tests: '#257de0' },
  dark: { setup: '#e76624', build: '#00a888', tests: '#338ced' },
} as const;

export const PHASE_LABELS: Record<CiPhase, string> = { waiting: 'Waiting', queue: 'Queue', setup: 'Setup', build: 'Build', tests: 'Tests', upload: 'Upload' };
const PHASES = Object.keys(PHASE_LABELS) as CiPhase[];

export function usePhaseColors(): Record<CiPhase, string> {
  const { colors, scheme } = useSkinTheme();
  return { waiting: colors.textMuted, queue: colors.textMuted, upload: colors.textMuted, ...HUES[scheme] };
}

/** One stretch of a phase on a track: waiting is a thin line, the queue an outline, work is filled. */
export function PhaseBar({ phase, at, height = 10 }: { phase: CiPhase; at: Placed; height?: number }) {
  const color = usePhaseColors()[phase];
  const thick = phase === 'waiting' ? 2 : height;
  return (
    <View style={{ position: 'absolute', left: `${at.leftPct}%`, width: `${at.widthPct}%`, minWidth: 2, top: '50%', height: thick, marginTop: -thick / 2, paddingRight: 1 }}>
      <View style={{ flex: 1, borderRadius: 2, backgroundColor: phase === 'queue' ? 'transparent' : color, borderWidth: phase === 'queue' ? 1 : 0, borderColor: color }} />
    </View>
  );
}

export function PhaseLegend() {
  return (
    <Row gap="md" wrap align="center" testID="RunTimeline-Legend">
      {PHASES.map((phase) => (
        <Row key={phase} gap="xs" align="center">
          <View style={{ width: 14, height: 10 }}><PhaseBar phase={phase} at={{ leftPct: 0, widthPct: 100 }} /></View>
          <Text variant="muted">{PHASE_LABELS[phase]}</Text>
        </Row>
      ))}
    </Row>
  );
}
