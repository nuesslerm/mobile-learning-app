import type { CiRunPage } from '@db/ci-store';
import { Logger } from '@lib/logging';
import { useSkinTheme } from '@lib/skin';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Card, CardContent, Chip, SearchPill } from '@lib/skin/ui';
import { useCallback, useRef, useState, type ComponentProps, type Ref } from 'react';
import { View } from 'react-native';

import { clockOf, jobsMatching, panBy, ticksOf, wholeRun, zoomBy, type TimeView } from '../../../domain/ci/runTimeline';
import { CardTitle } from '../../shared/StatusCard';

import { JobDetail } from './JobDetail';
import { JobRow, type RowNode } from './JobRow';
import { PhaseLegend } from './phases';
import { LABEL_W, Track } from './Track';

type KeyEvent = { nativeEvent: { key: string }; preventDefault: () => void };
type SearchField = NonNullable<ComponentProps<typeof SearchPill>['inputRef']> extends Ref<infer Node> ? Node : never;

function Axis({ view, compact }: { view: TimeView; compact: boolean }) {
  return (
    <Track compact={compact} height={18} label={compact ? null : <Text variant="muted" caps>Job</Text>}>
      <View style={{ flex: 1 }} testID="RunTimeline-Axis">
        {ticksOf(view, compact ? 5 : 8).map((tick) => (
          <View key={tick.atS} style={tick.pct > 92 ? { position: 'absolute', right: 0 } : { position: 'absolute', left: `${tick.pct}%` }}>
            <Text variant="muted">{clockOf(tick.atS)}</Text>
          </View>
        ))}
      </View>
    </Track>
  );
}

function Grid({ view, compact }: { view: TimeView; compact: boolean }) {
  const { colors } = useSkinTheme();
  return (
    <View pointerEvents="none" style={{ position: 'absolute', top: 0, bottom: 0, right: 0, left: compact ? 9 : LABEL_W + 3 }}>
      {ticksOf(view, compact ? 5 : 8).map((tick) => <View key={tick.atS} style={{ position: 'absolute', top: 0, bottom: 0, left: `${tick.pct}%`, width: 1, backgroundColor: colors.borderSubtle }} />)}
    </View>
  );
}

/** Every job on one time axis from the start of the run. On a desktop the arrow keys walk the jobs and move the axis, + and - zoom, 0 shows it all and / searches. */
export function RunTimeline({ page, compact, openedJob }: { page: CiRunPage; compact: boolean; openedJob: string | null }) {
  const whole = wholeRun(page);
  const wallS = page.run.wallS;
  const [view, setView] = useState<TimeView>(whole);
  const [query, setQuery] = useState('');
  const [onlyChain, setOnlyChain] = useState(false);
  const [open, setOpen] = useState<ReadonlySet<string>>(() => new Set(openedJob ? [openedJob] : []));
  const [focused, setFocused] = useState<string | null>(null);
  const [pointed, setPointed] = useState<string | null>(null);
  const rows = useRef(new Map<string, RowNode>());
  const field = useRef<SearchField>(null);
  const jobs = jobsMatching(page, query, onlyChain);
  const zoomed = view.toS - view.fromS < whole.toS;

  const toggle = useCallback((job: string) => {
    Logger.info('dashboards.ci_run.job_pressed', { job });
    setOpen((now) => {
      const next = new Set(now);
      if (!next.delete(job)) next.add(job);
      return next;
    });
  }, []);

  const zoom = (factor: number) => {
    const at = page.jobs.find((job) => job.job === focused);
    const middle = (view.fromS + view.toS) / 2;
    setView(zoomBy(view, factor, at ? Math.min(view.toS, Math.max(view.fromS, (at.fromS + at.toS) / 2)) : middle, wallS));
  };
  const walk = (by: number) => {
    const at = jobs.findIndex((job) => job.job === focused);
    const next = jobs[Math.min(jobs.length - 1, Math.max(0, at + by))];
    if (next) rows.current.get(next.job)?.focus();
  };
  const keys: Record<string, () => void> = {
    ArrowDown: () => walk(1),
    ArrowUp: () => walk(-1),
    ArrowRight: () => setView(panBy(view, 0.25, wallS)),
    ArrowLeft: () => setView(panBy(view, -0.25, wallS)),
    '+': () => zoom(0.5),
    '=': () => zoom(0.5),
    '-': () => zoom(2),
    '0': () => setView(whole),
    '/': () => field.current?.focus(),
  };
  const onKeyDown = (e: KeyEvent) => {
    const act = keys[e.nativeEvent.key];
    if (!act) return;
    e.preventDefault();
    act();
  };

  return (
    <Card testID="RunTimeline">
      <CardTitle>What each job did</CardTitle>
      <CardContent gap="sm">
        <Row gap="sm" align="center" wrap>
          <View style={{ flexGrow: 1, flexBasis: 220, maxWidth: compact ? undefined : 360 }}>
            <SearchPill value={query} onChangeText={setQuery} placeholder="Find a job or a target" inputRef={field} testID="RunTimeline-Search" />
          </View>
          <Chip label="Only what decided the finish" size="sm" selected={onlyChain} onPress={() => setOnlyChain(!onlyChain)} testID="RunTimeline-OnlyChain" />
          <Chip label="Zoom in" icon="plus" size="sm" onPress={() => zoom(0.5)} testID="RunTimeline-ZoomIn" />
          {zoomed ? <Chip label="Zoom out" size="sm" onPress={() => zoom(2)} testID="RunTimeline-ZoomOut" /> : null}
          {zoomed ? <Chip label="Whole run" size="sm" onPress={() => setView(whole)} testID="RunTimeline-Whole" /> : null}
        </Row>
        <PhaseLegend />
        {compact ? null : (
          <Text variant="muted" numberOfLines={1} testID="RunTimeline-Readout">{pointed ?? 'The jobs with a bar at the left decided when the run finished. Keys: arrows, Enter, + and −, 0, /'}</Text>
        )}
        <Axis view={view} compact={compact} />
        <View {...{ onKeyDown }} testID="RunTimeline-Jobs">
          <Grid view={view} compact={compact} />
          {jobs.map((job) => (
            <Stack key={job.job} gap="none">
              <JobRow
                ref={(node: RowNode | null) => void (node ? rows.current.set(job.job, node) : rows.current.delete(job.job))}
                job={job}
                view={view}
                compact={compact}
                decides={page.chain.includes(job.job)}
                open={open.has(job.job)}
                onToggle={toggle}
                onFocus={setFocused}
                onPoint={setPointed}
              />
              {open.has(job.job) ? <JobDetail job={job} levels={page.levels} view={view} compact={compact} query={query} /> : null}
            </Stack>
          ))}
        </View>
        {jobs.length === 0 ? <Text variant="muted" testID="RunTimeline-None">No job or target has that name.</Text> : null}
      </CardContent>
    </Card>
  );
}
