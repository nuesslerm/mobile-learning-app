import { Row, Stack } from '@lib/skin/layout';
import { Badge, Button, InsetGroup, ListItem, PageSheet, ScreenScroll, Tabs, Text, TextField } from '@lib/skin/ui';
import { Image, Pressable, ScrollView, View } from 'react-native';
import { useMemo, useState, type ReactNode } from 'react';

import { FLOW_REPORT_URL, flowFingerprintChanges, type FlowCatalog, type FlowFixture, type FlowScreen } from '../../domain/flowReport';
import { useFlowCatalog, useFlowFixture } from '../../state/flowQueries';
import { ReportState } from '../shared/StatusCard';

const PAGE_SIZE = 12;
const VIEWS = [{ label: 'Timeline', value: 'timeline' }, { label: 'Connections', value: 'connections' }] as const;

export function FlowsTab({ active }: { active: boolean }) {
  const catalog = useFlowCatalog();

  return (
    <View style={{ flex: 1, display: active ? 'flex' : 'none' }} testID="DashboardsFlows">
      <ScreenScroll testID="DashboardsFlows-Scroll">
        <Stack paddingX="lg" paddingY="md" gap="md">
          <ReportState result={catalog.data} label="flow catalog" testID="FlowCatalog">
            {(data) => <FlowCatalogView catalog={data} />}
          </ReportState>
          {catalog.data?.status === 'unreachable' ? <Button label="Retry" onPress={() => { void catalog.refetch(); }} /> : null}
        </Stack>
      </ScreenScroll>
    </View>
  );
}

function FlowCatalogView({ catalog }: { catalog: FlowCatalog }) {
  const [picked, setPicked] = useState(catalog.fixtures.find(({ name }) => name === 'agent-charts-cold-fixed-from-dashboards-dark') ?? catalog.fixtures[0]!);
  const [choosing, setChoosing] = useState(false);
  const [search, setSearch] = useState('');
  const [limit, setLimit] = useState(PAGE_SIZE);
  const fixture = useFlowFixture(picked.id);
  const terms = search.trim().toLowerCase().split(/\s+/);
  const choices = catalog.fixtures.filter((item) => {
    const text = `${item.area} ${item.name.replaceAll('-', ' ')} ${item.theme}`.toLowerCase();
    return terms.every((term) => text.includes(term));
  });

  return (
    <Stack gap="md">
      <Row align="center" distribute="between" gap="sm" wrap>
        <Stack gap="xs">
          <Text variant="large">{picked.area}</Text>
          <Text variant="muted">{picked.theme} recording</Text>
        </Stack>
        <Button label="Browse areas" emphasis="outline" size="regular" onPress={() => setChoosing(true)} testID="Flows-ChooseFixture" />
      </Row>
      <FlowSheet testID="Flows-AreaPicker" open={choosing} title="Browse areas" onClose={() => setChoosing(false)}>
        <TextField value={search} onChangeText={(text) => { setSearch(text); setLimit(PAGE_SIZE); }}
          placeholder="Search areas and recordings" testID="Flows-FixtureSearch" />
        <InsetGroup testID="Flows-FixtureResults">
          {choices.slice(0, limit).map((item) => (
            <FlowRow key={item.id} title={item.area} subtitle={item.name.replaceAll('-', ' ')} selected={item.id === picked.id}
              onPress={() => { setPicked(item); setChoosing(false); }} testID={`Flows-Fixture-${item.id}`} chevron />
          ))}
        </InsetGroup>
        {!choices.length ? <Text variant="muted">No matching recordings.</Text> : null}
        {limit < choices.length ? <Button label="Show more recordings" onPress={() => setLimit(limit + PAGE_SIZE)} /> : null}
      </FlowSheet>
      <ReportState result={fixture.data} label="flow fixture" testID="FlowFixture">
        {(data) => <FixtureView key={picked.id} fixture={data} />}
      </ReportState>
      {fixture.data?.status === 'unreachable' ? <Button label="Retry fixture" onPress={() => { void fixture.refetch(); }} /> : null}
    </Stack>
  );
}

function FlowSheet({ open, title, onClose, children, testID }: {
  open: boolean; title: string; onClose: () => void; children: ReactNode; testID: string;
}) {
  if (!open) return null;
  return (
    <PageSheet testID={testID} contentStyle={{ paddingHorizontal: 0 }}
      open={open} onOpenChange={(next) => { if (!next) onClose(); }}>
      <Stack paddingX="lg" paddingY="sm">
        <Row align="center" distribute="between" gap="sm" wrap>
          <Text variant="large">{title}</Text>
          <Button label="Close" emphasis="outline" size="regular" onPress={onClose} testID={`${testID}-Close`} />
        </Row>
      </Stack>
      <ScrollView style={{ flex: 1 }} keyboardShouldPersistTaps="handled" automaticallyAdjustKeyboardInsets>
        <Stack gap="md" padding="lg">{children}</Stack>
      </ScrollView>
    </PageSheet>
  );
}

function FixtureView({ fixture }: { fixture: FlowFixture }) {
  const [view, setView] = useState('timeline');
  const [focus, setFocus] = useState(fixture.start);
  const [showPaths, setShowPaths] = useState(false);
  const [search, setSearch] = useState('');
  const [limit, setLimit] = useState(PAGE_SIZE);
  const paths = useMemo(() => {
    const seen = new Set<string>();
    return fixture.paths.filter(([shortest, , steps]) => !shortest && steps.length)
      .sort((a, b) => a[2].length - b[2].length)
      .flatMap(([, to, steps]) => {
        const key = steps.join(',');
        if (seen.has(key)) return [];
        seen.add(key);
        const source = fixture.screens[fixture.edges[steps[0]!]![0]]!.name;
        const destination = fixture.screens[to]!.name;
        const actions = steps.map((step) => fixture.edges[step]![1]);
        return [{ key, steps, source, destination, actions }];
      });
  }, [fixture]);
  const [picked, setPicked] = useState(() => paths.findIndex(({ steps, source, destination }) =>
    steps.length >= 2 && source !== destination));
  const path = paths[Math.max(0, picked)];
  const matchingPaths = useMemo(() => {
    const terms = search.trim().toLowerCase().split(/\s+/);
    return paths.map((choice, index) => ({ choice, index })).filter(({ choice }) => {
      const text = [choice.source, choice.destination, ...choice.actions].join(' ').toLowerCase();
      return terms.every((term) => text.includes(term));
    });
  }, [paths, search]);

  return (
    <Stack gap="md">
      <Tabs variant="underline" tabs={VIEWS} value={view} onValueChange={setView} testID="Flows-View" />
      {view === 'connections' ? (
        <Connections fixture={fixture} focus={focus} onFocus={setFocus} />
      ) : path ? (
        <Stack gap="md">
          <FlowRow title="Browse paths" subtitle={`${path.source} → ${path.destination} · ${path.steps.length} ${path.steps.length === 1 ? 'step' : 'steps'}`}
            label={`Browse paths. Current path from ${path.source} to ${path.destination}`}
            onPress={() => setShowPaths(true)} testID="Flows-ChoosePath" chevron />
          <FlowSheet testID="Flows-PathPicker" open={showPaths} title="Browse paths" onClose={() => setShowPaths(false)}>
            <TextField value={search} onChangeText={(text) => { setSearch(text); setLimit(PAGE_SIZE); }}
              placeholder="Search screens or actions" accessibilityLabel="Search paths" testID="Flows-PathSearch" />
            <Text variant="muted">{matchingPaths.length} {matchingPaths.length === 1 ? 'path' : 'paths'}</Text>
            <InsetGroup testID="Flows-PathResults">
              {matchingPaths.slice(0, limit).map(({ choice, index }) => (
                <FlowRow key={choice.key} testID={`Flows-Path-${index}`} title={`To ${choice.destination}`}
                  subtitle={choice.actions.length > 3
                    ? `${choice.actions.slice(0, 2).join(' → ')} → … → ${choice.actions[choice.actions.length - 1]} · ${choice.steps.length} steps`
                    : choice.actions.join(' → ')}
                  onPress={() => { setPicked(index); setShowPaths(false); }} selected={path === choice} chevron />
              ))}
            </InsetGroup>
            {limit < matchingPaths.length ? <Button label="Show more paths" onPress={() => setLimit(limit + PAGE_SIZE)} /> : null}
          </FlowSheet>
          <Timeline key={path.key} fixture={fixture} steps={path.steps} />
        </Stack>
      ) : <Text variant="muted">This recording has no paths.</Text>}
    </Stack>
  );
}

function Timeline({ fixture, steps }: { fixture: FlowFixture; steps: number[] }) {
  const [current, setCurrent] = useState(0);
  const [showSteps, setShowSteps] = useState(false);
  const [limit, setLimit] = useState(PAGE_SIZE);
  const [from, action, to] = fixture.edges[steps[current]!]!;
  return (
    <Stack gap="md" testID="Flows-Timeline">
      <Row align="center" distribute="between" gap="sm" wrap>
        <Button label="Previous" size="regular" disabled={current === 0} onPress={() => setCurrent(current - 1)} testID="Flows-PreviousStep" />
        <Button label={`Step ${current + 1} of ${steps.length}`} emphasis="outline" size="regular"
          accessibilityLabel={`Browse steps. Step ${current + 1} of ${steps.length}`} onPress={() => setShowSteps(true)} testID="Flows-BrowseSteps" />
        <Button label="Next" size="regular" disabled={current + 1 === steps.length} onPress={() => setCurrent(current + 1)} testID="Flows-NextStep" />
      </Row>
      <StepDetail key={current} label={action} source={fixture.screens[from]!} destination={fixture.screens[to]!} />
      <FlowSheet testID="Flows-StepPicker" open={showSteps} title="Path steps" onClose={() => setShowSteps(false)}>
        <InsetGroup testID="Flows-StepList">
          {steps.slice(0, limit).map((edge, index) => {
            const [source, actionLabel, destination] = fixture.edges[edge]!;
            return <FlowRow key={index} selected={index === current} title={`${index + 1}. ${actionLabel}`}
              subtitle={`${source === destination ? 'Stayed on' : fixture.screens[source]!.name === fixture.screens[destination]!.name ? 'Updated' : 'Reached'} ${fixture.screens[destination]!.name}`}
              onPress={() => { setCurrent(index); setShowSteps(false); }} testID={`Flows-Step-${index + 1}`} chevron />;
          })}
        </InsetGroup>
        {limit < steps.length ? <Button label="Show more steps" onPress={() => setLimit(limit + PAGE_SIZE)} /> : null}
      </FlowSheet>
    </Stack>
  );
}

function StepDetail({ label, source, destination }: { label: string; source: FlowScreen; destination: FlowScreen }) {
  const [before, setBefore] = useState(false);
  const [details, setDetails] = useState(false);
  const changes = flowFingerprintChanges(source, destination);
  const screen = before ? source : destination;
  return (
    <Stack gap="sm">
      <Text variant="large" testID="Flows-CurrentAction">{label}</Text>
      <Row align="center" gap="sm" wrap>
        <Button label="Before" size="regular" selected={before} onPress={() => setBefore(true)} testID="Flows-Before" />
        <Button label="After" size="regular" selected={!before} onPress={() => setBefore(false)} testID="Flows-After" />
        <Button label="Fingerprint" size="regular" emphasis="outline" onPress={() => setDetails(true)} testID="Flows-InspectFingerprint" />
      </Row>
      <ScreenPreview key={screen.fingerprint} screen={screen} />
      <Text variant="muted" testID="Flows-StepChange">{source.fingerprint === destination.fingerprint ? 'Same screen fingerprint' : changes.length ? `Changed: ${changes.join(', ')}` : 'Screen fingerprint changed'}</Text>
      <FlowSheet testID="Flows-FingerprintSheet" open={details} title={screen.name} onClose={() => setDetails(false)}>
        <Fingerprint screen={screen} />
      </FlowSheet>
    </Stack>
  );
}

function ScreenPreview({ screen }: { screen: FlowScreen }) {
  const [expanded, setExpanded] = useState(false);
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const uri = screen.preview ? `${FLOW_REPORT_URL}previews/${screen.preview}.webp` : undefined;
  return (
    <Stack gap="xs">
      <Text variant="muted">{screen.name}</Text>
      {uri && !failed ? (
        <Pressable onPress={() => setExpanded(true)} accessibilityRole="button"
          accessibilityLabel={`Enlarge screenshot of ${screen.name}`} testID="Flows-EnlargeScreenshot">
          <Image key={attempt} source={{ uri }} style={{ width: '100%', height: 360 }} resizeMode="contain"
            onError={() => setFailed(true)} testID="Flows-Screenshot" />
        </Pressable>
      ) : uri ? (
        <Button label="Retry screenshot" onPress={() => { setAttempt(attempt + 1); setFailed(false); }} />
      ) : <Text variant="muted">No screenshot was saved for this screen.</Text>}
      {uri ? <FlowSheet testID="Flows-ScreenshotSheet" open={expanded} title={screen.name} onClose={() => setExpanded(false)}>
        <Image source={{ uri }} resizeMode="contain" style={{ width: '100%', height: 560 }}
          accessibilityLabel={`${screen.name} screenshot`} testID="Flows-LargeScreenshot" />
      </FlowSheet> : null}
    </Stack>
  );
}

function Fingerprint({ screen }: { screen: FlowScreen }) {
  const fields: [string, ReactNode][] = [
    ['Platform', screen.platform], ['Route', screen.route ?? 'No explicit route'],
    ['Visible hierarchy', screen.visible ?? 'Unavailable'], ['Offered actions', screen.actions],
    ['Overlays', screen.overlays.join(', ') || 'None'], ['Landmarks', screen.landmarks.join(', ') || 'None'],
    ['State fields', screen.fields.join(', ') || 'None'],
  ];
  return (
    <Stack gap="sm" testID="Flows-Fingerprint">
      <Text variant="large">Screen fingerprint</Text>
      <Text selectable testID="Flows-FingerprintHash">{screen.fingerprint}</Text>
      <Badge label={screen.match ? 'Verified from saved inputs' : 'Partial input reconstruction'} tone="muted" />
      {fields.map(([name, value]) => <Stack key={name}><Text variant="muted">{name}</Text><Text>{value}</Text></Stack>)}
      <Text variant="muted">SHA-256 of the platform, screen identity, normalized visible hierarchy, and sorted action keys. Screenshots are linked separately.</Text>
    </Stack>
  );
}

function Connections({ fixture, focus, onFocus }: { fixture: FlowFixture; focus: number; onFocus: (value: number) => void }) {
  const screen = fixture.screens[focus]!;
  const incoming = fixture.edges.filter(([from, , to]) => to === focus && from !== focus);
  const outgoing = fixture.edges.filter(([from]) => from === focus);
  const [limit, setLimit] = useState(PAGE_SIZE);

  return (
    <Stack gap="md" testID="Flows-Connections">
      <Button label="Fixture start" emphasis="plain" onPress={() => { onFocus(fixture.start); setLimit(PAGE_SIZE); }} />
      <Text variant="large">{screen.name}</Text>
      {([['Incoming', incoming, 0], ['Outgoing', outgoing, 2]] as const).map(([label, edges, neighbor]) => (
        <Stack key={label} gap="xs">
          <Text variant="large">{label} · {edges.length}</Text>
          {edges.slice(0, limit).map((edge, index) => <FlowRow key={index} testID={`Flows-Connection-${label}-${index}`} title={edge[1]} subtitle={fixture.screens[edge[neighbor]]!.name}
            onPress={() => { onFocus(edge[neighbor]); setLimit(PAGE_SIZE); }} />)}
        </Stack>
      ))}
      {Math.max(incoming.length, outgoing.length) > limit ? <Button label="Show more connections" onPress={() => setLimit(limit + PAGE_SIZE)} /> : null}
      <ScreenPreview key={screen.fingerprint} screen={screen} />
      <Fingerprint screen={screen} />
    </Stack>
  );
}


function FlowRow({ title, subtitle, selected, onPress, testID, label, chevron }: {
  title: string; subtitle: string; selected?: boolean; onPress: () => void; testID: string; label?: string; chevron?: boolean;
}) {
  return (
    <ListItem variant="grouped" selected={selected} onPress={onPress} testID={testID}
      accessibilityLabel={label ?? `${title}. ${subtitle}`} showChevron={chevron}>
      <Stack gap="xs" paddingY="xs">
        <Text variant={selected ? 'strong' : 'body'}>{title}</Text>
        <Text variant="muted">{subtitle}</Text>
      </Stack>
    </ListItem>
  );
}
