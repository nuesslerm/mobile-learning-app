import { Row, Stack } from '@lib/skin/layout';
import { Badge, Button, ListItem, ScreenScroll, Tabs, Text, TextField } from '@lib/skin/ui';
import { Image, View } from 'react-native';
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
  const choices = catalog.fixtures.filter((item) => `${item.area} ${item.name} ${item.theme}`.toLowerCase().includes(search.trim().toLowerCase()));

  return (
    <Stack gap="md">
      <Row align="center" distribute="between" gap="sm" wrap>
        <Stack gap="xs">
          <Text variant="large">Flow explorer</Text>
          <Text variant="muted">{picked.area} · {picked.theme}</Text>
        </Stack>
        <Button label={choosing ? 'Done' : 'Change fixture'} emphasis="outline" onPress={() => setChoosing(!choosing)} testID="Flows-ChooseFixture" />
      </Row>
      {choosing ? (
        <Stack gap="sm">
          <TextField value={search} onChangeText={(text) => { setSearch(text); setLimit(PAGE_SIZE); }} placeholder="Search areas and fixtures" />
          {choices.slice(0, limit).map((item) => (
            <FlowRow key={item.id} title={item.area} subtitle={item.name} onPress={() => { setPicked(item); setChoosing(false); }} testID={`Flows-Fixture-${item.id}`} />
          ))}
          {!choices.length ? <Text variant="muted">No matching fixtures.</Text> : null}
          {limit < choices.length ? <Button label="Show more fixtures" onPress={() => setLimit(limit + PAGE_SIZE)} /> : null}
        </Stack>
      ) : (
        <ReportState result={fixture.data} label="flow fixture" testID="FlowFixture">
          {(data) => <FixtureView key={picked.id} fixture={data} />}
        </ReportState>
      )}
      {!choosing && fixture.data?.status === 'unreachable' ? <Button label="Retry fixture" onPress={() => { void fixture.refetch(); }} /> : null}
    </Stack>
  );
}

function pathStart(fixture: FlowFixture, path: FlowFixture['paths'][number]) {
  const first = path[2][0];
  return first === undefined ? path[1] : fixture.edges[first]![0];
}

function FixtureView({ fixture }: { fixture: FlowFixture }) {
  const [view, setView] = useState('timeline');
  const [focus, setFocus] = useState(fixture.start);
  const [showPaths, setShowPaths] = useState(false);
  const [limit, setLimit] = useState(PAGE_SIZE);
  const paths = useMemo(() => fixture.paths
    .filter(([shortest, , steps]) => !shortest && steps.length)
    .sort((a, b) => a[2].length - b[2].length), [fixture]);
  const [picked, setPicked] = useState(() => paths.findIndex((path) =>
    path[2].length >= 2 && fixture.screens[pathStart(fixture, path)]!.name !== fixture.screens[path[1]]!.name));
  const path = paths[Math.max(0, picked)];

  return (
    <Stack gap="md">
      <Tabs variant="underline" tabs={VIEWS} value={view} onValueChange={setView} testID="Flows-View" />
      {view === 'connections' ? (
        <Connections fixture={fixture} focus={focus} onFocus={setFocus} />
      ) : path ? (
        <Stack gap="md">
          <Row align="center" distribute="between" gap="sm" wrap>
            <Stack gap="xs">
              <Text variant="large">{fixture.screens[pathStart(fixture, path)]!.name} → {fixture.screens[path[1]]!.name}</Text>
              <Text variant="muted">{path[2].length} recorded steps</Text>
            </Stack>
            <Button label={showPaths ? 'Done' : 'Change path'} emphasis="plain" onPress={() => setShowPaths(!showPaths)} testID="Flows-ChoosePath" />
          </Row>
          {showPaths ? <Stack gap="xs">
            {paths.slice(0, limit).map((choice, index) => (
              <FlowRow key={index} testID={`Flows-Path-${index}`} title={fixture.screens[choice[1]]!.name} subtitle={`${choice[2].length} steps from ${fixture.screens[pathStart(fixture, choice)]!.name}`}
                onPress={() => { setPicked(index); setShowPaths(false); }} />
            ))}
            {limit < paths.length ? <Button label="Show more paths" onPress={() => setLimit(limit + PAGE_SIZE)} /> : null}
          </Stack> : <Timeline key={picked} fixture={fixture} steps={path[2]} />}
        </Stack>
      ) : <Text variant="muted">This fixture has no recorded paths.</Text>}
    </Stack>
  );
}

function Timeline({ fixture, steps }: { fixture: FlowFixture; steps: number[] }) {
  const [current, setCurrent] = useState(0);
  const page = Math.floor(current / PAGE_SIZE);
  const start = page * PAGE_SIZE;
  const end = Math.min(start + PAGE_SIZE, steps.length);
  const [detailFrom, detailAction, detailTo] = fixture.edges[steps[current]!]!;
  return (
    <Stack gap="sm" testID="Flows-Timeline">
      {steps.slice(start, end).map((edge, index) => {
        const [from, action, to] = fixture.edges[edge]!;
        const position = start + index;
        const selected = position === current;
        const source = fixture.screens[from]!;
        const destination = fixture.screens[to]!;
        return (
          <Stack key={position} gap="xs">
            <FlowRow selected={selected} title={`${position + 1}. ${action}`}
              subtitle={`${from === to ? 'Stayed on' : source.name === destination.name ? 'Updated' : 'Reached'} ${destination.name}`}
              onPress={() => setCurrent(position)} testID={`Flows-Step-${position + 1}`} />
          </Stack>
        );
      })}
      {steps.length > PAGE_SIZE ? (
        <Row align="center" distribute="between">
          <Button label="Previous steps" disabled={start === 0} onPress={() => setCurrent(start - PAGE_SIZE)} />
          <Text variant="muted">{start + 1}–{end} of {steps.length}</Text>
          <Button label="More steps" disabled={end === steps.length} onPress={() => setCurrent(end)} />
        </Row>
      ) : null}
      <StepDetail key={current} label={detailAction} source={fixture.screens[detailFrom]!} destination={fixture.screens[detailTo]!} />
    </Stack>
  );
}

function StepDetail({ label, source, destination }: { label: string; source: FlowScreen; destination: FlowScreen }) {
  const [before, setBefore] = useState(false);
  const [details, setDetails] = useState(false);
  const changes = flowFingerprintChanges(source, destination);
  const screen = before ? source : destination;
  return (
    <Stack gap="md" padding="md" surface="group" radius="md">
      <Text variant="strong">{label}</Text>
      <Row align="center" gap="sm" wrap>
        <Button label="Before" selected={before} onPress={() => setBefore(true)} testID="Flows-Before" />
        <Button label="After" selected={!before} onPress={() => setBefore(false)} testID="Flows-After" />
        <Button label={details ? 'Hide fingerprint' : 'Fingerprint'} emphasis="plain" onPress={() => setDetails(!details)} testID="Flows-InspectFingerprint" />
      </Row>
      <ScreenPreview screen={screen} />
      <Text variant="muted" testID="Flows-StepChange">{source.fingerprint === destination.fingerprint ? 'Same screen fingerprint' : changes.length ? `Changed: ${changes.join(', ')}` : 'Screen fingerprint changed'}</Text>
      {details ? <Fingerprint screen={screen} /> : null}
    </Stack>
  );
}

function ScreenPreview({ screen }: { screen: FlowScreen }) {
  return (
    <Stack gap="xs" align="center">
      <Text>{screen.name}</Text>
      {screen.preview ? (
        <Image source={{ uri: `${FLOW_REPORT_URL}previews/${screen.preview}.webp` }}
          style={{ width: 182, height: 320 }} resizeMode="contain" accessibilityLabel={`${screen.name} screenshot`} testID="Flows-Screenshot" />
      ) : <Text variant="muted">No hosted screenshot for this checkpoint.</Text>}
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
      <ScreenPreview screen={screen} />
      <Fingerprint screen={screen} />
      {([['Incoming', incoming, 0], ['Outgoing', outgoing, 2]] as const).map(([label, edges, neighbor]) => (
        <Stack key={label} gap="xs">
          <Text variant="large">{label} · {edges.length}</Text>
          {edges.slice(0, limit).map((edge, index) => <FlowRow key={index} testID={`Flows-Connection-${label}-${index}`} title={edge[1]} subtitle={fixture.screens[edge[neighbor]]!.name}
            onPress={() => { onFocus(edge[neighbor]); setLimit(PAGE_SIZE); }} />)}
        </Stack>
      ))}
      {Math.max(incoming.length, outgoing.length) > limit ? <Button label="Show more connections" onPress={() => setLimit(limit + PAGE_SIZE)} /> : null}
    </Stack>
  );
}


function FlowRow({ title, subtitle, selected, onPress, testID }: {
  title: string; subtitle: string; selected?: boolean; onPress: () => void; testID: string;
}) {
  return (
    <ListItem variant="grouped" selected={selected} onPress={onPress} testID={testID}>
      <Stack gap="xs" paddingY="sm">
        <Text variant={selected ? 'strong' : 'body'}>{title}</Text>
        <Text variant="muted">{subtitle}</Text>
      </Stack>
    </ListItem>
  );
}
