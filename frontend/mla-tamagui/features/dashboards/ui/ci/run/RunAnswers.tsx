import type { CiRunPage } from '@db/ci-store';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Card, CardContent, ListItem, ProgressBar } from '@lib/skin/ui';
import { useState, type ReactNode } from 'react';
import { View } from 'react-native';

import { cacheOf, whereOf, whyOf, type Cause, type Why } from '../../../domain/ci/runAnswers';
import { clockOf } from '../../../domain/ci/runTimeline';
import { formatDuration, plural } from '../../../domain/figures';
import { CardTitle } from '../../shared/StatusCard';

import { idleSentence } from './loadWords';
import { PHASE_LABELS, PhaseBar } from './phases';

const CAUSES = 5;

function Line({ label, value, testID }: { label: string; value: string; testID?: string }) {
  return (
    <Row gap="sm" align="center" testID={testID}>
      <Text variant="small" grow numberOfLines={1}>{label}</Text>
      <Text variant="strong">{value}</Text>
    </Row>
  );
}

/** The end of a path, which is what tells two files apart. */
const tail = (path: string) => (path.length <= 44 ? path : `…${path.slice(-43)}`);

function whyWords({ planned, total, known }: Why): string {
  if (total === 0) return known ? 'It had no target to check.' : 'What it planned was not kept.';
  if (planned === 0) return `Every one of its ${plural(total, 'target')} had passed before with the same inputs.`;
  return `${planned} of ${plural(total, 'target')} had no earlier pass with the same inputs.`;
}

/** One cause, pressed to list the targets it made run. */
function CauseRow({ cause, index }: { cause: Cause; index: number }) {
  const [open, setOpen] = useState(false);
  const words = `${cause.isFile ? tail(cause.what) : cause.what} · ${plural(cause.targets.length, 'target')}`;
  return (
    <ListItem variant="standalone" showChevron accessibilityLabel={words} onPress={() => setOpen(!open)} testID={`RunWhy-Cause-${index}`}>
      <Stack gap="xs" fill>
        <Text variant="small">{words}</Text>
        {open ? <Text variant="muted" testID={`RunWhy-Cause-${index}-Targets`}>{cause.targets.join('\n')}</Text> : null}
      </Stack>
    </ListItem>
  );
}

function WhyCard({ page }: { page: CiRunPage }) {
  const why = whyOf(page);
  const more = why.causes.length - CAUSES;
  return (
    <Card testID="RunWhy">
      <CardTitle>Why did it run?</CardTitle>
      <CardContent gap="sm">
        <Text testID="RunWhy-Answer">{whyWords(why)}</Text>
        {why.known || why.total === 0 ? null : <Text variant="muted" testID="RunWhy-Unknown">The reasons of this run were not kept.</Text>}
        {why.causes.slice(0, CAUSES).map((cause, index) => <CauseRow key={cause.what} cause={cause} index={index} />)}
        {more > 0 ? <Text variant="muted">{`and ${more} more, on each target below`}</Text> : null}
      </CardContent>
    </Card>
  );
}

function WhereCard({ page }: { page: CiRunPage }) {
  const { phases, slowest } = whereOf(page);
  const total = phases.reduce((sum, p) => sum + p.seconds, 0);
  let before = 0;
  const parts = phases.map(({ phase, seconds }) => {
    const at = { leftPct: (before / total) * 100, widthPct: (seconds / total) * 100 };
    before += seconds;
    return { phase, seconds, at };
  });
  return (
    <Card testID="RunWhere">
      <CardTitle>Where did the time go?</CardTitle>
      <CardContent gap="sm">
        <View style={{ height: 14 }}>{parts.map((part) => <PhaseBar key={part.phase} phase={part.phase} at={part.at} height={14} />)}</View>
        <Stack gap="xs">
          {parts.map(({ phase, seconds }) => (
            <Row key={phase} gap="sm" align="center" testID={`RunWhere-${phase}`}>
              <View style={{ width: 14, height: 10 }}><PhaseBar phase={phase} at={{ leftPct: 0, widthPct: 100 }} /></View>
              <Text variant="small" grow>{PHASE_LABELS[phase]}</Text>
              <Text variant="strong">{formatDuration(seconds)}</Text>
            </Row>
          ))}
        </Stack>
        <Text variant="muted" testID="RunWhere-Chain">{`Decided by ${page.chain.join(' → ')}.`}</Text>
        {slowest ? (
          <Text variant="muted" testID="RunWhere-Slowest">
            {`Slowest job: ${slowest.job.job}, ${formatDuration(slowest.seconds)}.${slowest.load ? ` Busiest at ${clockOf(slowest.load.peakAtS)}. ${idleSentence(slowest.load)}` : ''}`}
          </Text>
        ) : null}
      </CardContent>
    </Card>
  );
}

function Share({ label, part, whole, testID }: { label: string; part: number; whole: number; testID: string }) {
  return (
    <Stack gap="xs" testID={testID}>
      <Line label={label} value={`${part} of ${whole}`} />
      <ProgressBar ratio={whole === 0 ? 0 : part / whole} testID={`${testID}-Bar`} />
    </Stack>
  );
}

function CacheCard({ page }: { page: CiRunPage }) {
  const cache = cacheOf(page);
  return (
    <Card testID="RunCache">
      <CardTitle>What did the cache do?</CardTitle>
      <CardContent gap="sm">
        {cache.off ? <Text tone="danger" testID="RunCache-Off">{`It was off: ${cache.off}.`}</Text> : null}
        {cache.total > 0 ? <Share label="Targets that did not run again" part={cache.reused} whole={cache.total} testID="RunCache-Targets" /> : null}
        {cache.compiler ? <Share label="Compilations taken from it" part={cache.compiler.hits} whole={cache.compiler.asked} testID="RunCache-Compiler" /> : <Text variant="muted">Nothing was compiled.</Text>}
        <Text variant={cache.refused > 0 ? 'small' : 'muted'} testID="RunCache-Writes">{`${cache.writes} results saved, ${cache.refused === 0 ? 'none' : cache.refused} refused.`}</Text>
      </CardContent>
    </Card>
  );
}

function Column({ wide, children }: { wide: boolean; children: ReactNode }) {
  return <View style={wide ? { flex: 1, minWidth: 0 } : undefined}>{children}</View>;
}

/** The three questions a run is opened with. */
export function RunAnswers({ page, wide }: { page: CiRunPage; wide: boolean }) {
  return (
    <View style={{ flexDirection: wide ? 'row' : 'column', alignItems: wide ? 'flex-start' : 'stretch', gap: 12 }} testID="RunAnswers">
      <Column wide={wide}><WhyCard page={page} /></Column>
      <Column wide={wide}><WhereCard page={page} /></Column>
      <Column wide={wide}><CacheCard page={page} /></Column>
    </View>
  );
}
