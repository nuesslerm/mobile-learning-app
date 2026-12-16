import { useLifetime } from '@lib/effects';
import { Logger } from '@lib/logging';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Badge, Button, InsetGroup, ListItem, PageSheet, ScreenScroll, Separator, Tabs, Text as SelectableText, TextField } from '@lib/skin/ui';
import { FlatList, Image, Pressable, ScrollView, View } from 'react-native';
import { useMemo, useRef, useState, type ReactNode } from 'react';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { describeFlowAction, FLOW_LAYOUTS, flowLayoutOf, recordedFlowPaths, type FlowLayout, type RecordedFlow } from '../../domain/flowLayouts';
import { FLOW_REPORT_URL, flowFingerprintChanges, type FlowCatalog, type FlowFixture, type FlowScreen } from '../../domain/flowReport';
import { useFlowCatalog, useFlowFixture } from '../../state/flowQueries';
import { ReportState } from '../shared/StatusCard';

const PAGE_SIZE = 12;

export function FlowsTab({ active, fixedLayout }: { active: boolean; fixedLayout?: FlowLayout }) {
  const catalog = useFlowCatalog();
  const [pickedId, setPickedId] = useState<number>();
  const [pickedLayout, setPickedLayout] = useState<FlowLayout>('storyboard');
  const [trial, setTrial] = useState<{ layout: FlowLayout; startedAt: number }>();
  const layout = fixedLayout ?? trial?.layout ?? pickedLayout;
  const mode = fixedLayout ? 'fixed' : trial ? 'assigned' : 'compare';
  const startTrial = () => {
    const assigned = FLOW_LAYOUTS[Math.floor(Math.random() * FLOW_LAYOUTS.length)]!.value;
    setPickedId(undefined);
    setTrial({ layout: assigned, startedAt: Date.now() });
  };
  return (
    <View style={{ flex: 1, display: active ? 'flex' : 'none' }} testID="DashboardsFlows">
      {active ? <LayoutExposure key={`exposure-${mode}-${layout}`} layout={layout} mode={mode} /> : null}
      {fixedLayout ? null : <Stack paddingX="lg" paddingY="xs">
        {trial ? (
          <Row align="center" gap="md">
            <Button label="End trial" emphasis="outline" onPress={() => {
              Logger.info('dashboards.flows.trial_ended', { layout, elapsedMs: Date.now() - trial.startedAt });
              setTrial(undefined);
            }} testID="Flows-EndTrial" />
            <Text variant="muted">Layout trial</Text>
          </Row>
        ) : <>
          <Tabs variant="underline" tabs={FLOW_LAYOUTS} value={layout}
            onValueChange={(value) => { const next = flowLayoutOf(value); if (next) setPickedLayout(next); }} testID="Flows-Layout" />
          <Button label="Start randomized trial" emphasis="plain" onPress={startTrial} testID="Flows-StartTrial" />
        </>}
      </Stack>}
      <ScreenScroll key={`${mode}-${layout}`} testID="DashboardsFlows-Scroll">
        <Stack paddingX="lg" paddingY="md" gap="md">
          <ReportState result={catalog.data} label="flow catalog" testID="FlowCatalog">
            {(data) => <FlowCatalogView catalog={data} layout={layout} pickedId={pickedId} onPick={setPickedId} />}
          </ReportState>
          {catalog.data?.status === 'unreachable' ? <Button label="Retry" onPress={() => { void catalog.refetch(); }} /> : null}
        </Stack>
      </ScreenScroll>
    </View>
  );
}

function LayoutExposure({ layout, mode }: { layout: FlowLayout; mode: 'fixed' | 'assigned' | 'compare' }) {
  useLifetime(() => { Logger.info('dashboards.flows.layout_opened', { layout, mode }); });
  return null;
}

function FlowCatalogView({ catalog, layout, pickedId, onPick }: {
  catalog: FlowCatalog; layout: FlowLayout; pickedId?: number; onPick: (id: number) => void;
}) {
  const picked = catalog.fixtures.find(({ id }) => id === pickedId)
    ?? catalog.fixtures.find(({ name }) => name === 'agent-charts-cold-fixed-from-dashboards-dark')
    ?? catalog.fixtures[0]!;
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
              onPress={() => { onPick(item.id); setChoosing(false); }} testID={`Flows-Fixture-${item.id}`} chevron />
          ))}
        </InsetGroup>
        {!choices.length ? <Text variant="muted">No matching recordings.</Text> : null}
        {limit < choices.length ? <Button label="Show more recordings" onPress={() => setLimit(limit + PAGE_SIZE)} /> : null}
      </FlowSheet>
      <ReportState result={fixture.data} label="flow fixture" testID="FlowFixture">
        {(data) => <FixtureView key={picked.id} fixture={data} fixtureId={picked.id} layout={layout} />}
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
        <Row align="center" gap="md" wrap>
          <Button label="Close" emphasis="outline" size="regular" onPress={onClose} testID={`${testID}-Close`} />
          <Text variant="large">{title}</Text>
        </Row>
      </Stack>
      <ScrollView style={{ flex: 1 }} keyboardShouldPersistTaps="handled" automaticallyAdjustKeyboardInsets>
        <Stack gap="md" padding="lg">{children}</Stack>
      </ScrollView>
    </PageSheet>
  );
}

function FixtureView({ fixture, fixtureId, layout }: { fixture: FlowFixture; fixtureId: number; layout: FlowLayout }) {
  if (layout === 'branches') return <Connections fixture={fixture} fixtureId={fixtureId} />;
  return <PathBrowser fixture={fixture} fixtureId={fixtureId} layout={layout} />;
}

function PathBrowser({ fixture, fixtureId, layout }: {
  fixture: FlowFixture; fixtureId: number; layout: 'storyboard' | 'timeline';
}) {
  const paths = useMemo(() => recordedFlowPaths(fixture), [fixture]);
  const [picked, setPicked] = useState<RecordedFlow>();
  const [search, setSearch] = useState('');
  const [limit, setLimit] = useState(PAGE_SIZE);
  const phrase = search.trim().toLowerCase().replace(/\s+/g, ' ');
  const matches = paths.filter((path) => [path.source.name, path.destination.name, path.title, ...path.actions]
    .some((value) => value.toLowerCase().includes(phrase)));

  if (picked && layout === 'timeline') {
    return (
      <Stack gap="sm">
        <Row align="center" gap="sm" wrap>
          <Button label="All paths" emphasis="outline" size="regular" onPress={() => setPicked(undefined)} testID="Flows-AllPaths" />
          <Text variant="muted">{picked.steps.length} {picked.steps.length === 1 ? 'step' : 'steps'}</Text>
        </Row>
        <Text variant="heading">{picked.title}</Text>
        <VisualTimeline fixture={fixture} fixtureId={fixtureId} steps={picked.steps} />
      </Stack>
    );
  }
  return (
    <Stack gap="sm" testID={layout === 'storyboard' ? 'Flows-Library' : 'Flows-TimelineLibrary'}>
      <Text variant="heading">{layout === 'storyboard' ? 'Recorded journeys' : 'Choose a timeline'}</Text>
      <TextField value={search} onChangeText={(text) => { setSearch(text); setLimit(PAGE_SIZE); }}
        placeholder="Search screens or actions" accessibilityLabel="Search paths" testID="Flows-PathSearch" />
      <InsetGroup testID="Flows-PathResults">
        {matches.slice(0, limit).map((path) => {
          const label = `${path.title}. ${path.steps.length} ${path.steps.length === 1 ? 'step' : 'steps'} from ${path.source.name} to ${path.destination.name}`;
          return (
            <ListItem key={path.key} variant="grouped" showChevron testID={`Flows-Path-${path.key}`} accessibilityLabel={label}
              onPress={() => {
                Logger.info('dashboards.flows.path_opened', { layout, fixtureId, edges: path.steps.length, terminalEdge: path.steps[path.steps.length - 1] });
                setPicked(path);
              }}>
              <Row align="center" gap="md" fill>
                {layout === 'storyboard' && path.destination.preview ? (
                  <Image source={{ uri: `${FLOW_REPORT_URL}previews/${path.destination.preview}.webp` }}
                    style={{ width: 52, height: 80 }} resizeMode="contain" accessible={false} />
                ) : null}
                <View style={{ flex: 1, minWidth: 0 }}>
                  <Stack gap="xs" paddingY="sm">
                    <Text variant="strong">{path.title}</Text>
                    <Text variant="muted">{path.destination.name} · {path.steps.length} {path.steps.length === 1 ? 'step' : 'steps'}</Text>
                    {path.actions.length > 1 ? <Text variant="small">Starts with {describeFlowAction(path.actions[0]!)}</Text> : null}
                  </Stack>
                </View>
              </Row>
            </ListItem>
          );
        })}
      </InsetGroup>
      {matches.length === 0 ? <Text variant="muted">{paths.length ? 'No matching paths.' : 'This recording has no paths.'}</Text> : null}
      {matches.length > limit ? <Button label="Show more paths" onPress={() => setLimit(limit + PAGE_SIZE)} /> : null}
      {layout === 'storyboard' && picked ? <ReplayViewer fixture={fixture} fixtureId={fixtureId} path={picked}
        onClose={() => setPicked(undefined)} /> : null}
    </Stack>
  );
}

const REPLAY_THUMB_WIDTH = 72;

function ReplayFilmstrip({ frames, actions, index, onSelect }: {
  frames: FlowScreen[]; actions: RecordedFlow['actions']; index: number; onSelect: (position: number) => void;
}) {
  const strip = useRef<FlatList<FlowScreen>>(null);
  const initialIndex = useRef(index).current;
  const positioned = useRef(false);
  const [width, setWidth] = useState(0);
  const inset = Math.max(0, (width - REPLAY_THUMB_WIDTH) / 2);

  return (
    <View testID="Flows-Filmstrip" onLayout={(event) => setWidth(event.nativeEvent.layout.width)}>
      <FlatList ref={strip} data={frames} horizontal showsHorizontalScrollIndicator={false}
        style={{ height: 72, flexGrow: 0 }} contentContainerStyle={{ paddingHorizontal: inset }}
        keyExtractor={(_, position) => String(position)}
        snapToInterval={REPLAY_THUMB_WIDTH} decelerationRate="fast" scrollEventThrottle={16}
        onContentSizeChange={(contentWidth) => {
          if (positioned.current || width === 0 || contentWidth < inset * 2 + frames.length * REPLAY_THUMB_WIDTH - 1) return;
          strip.current?.scrollToOffset({ offset: initialIndex * REPLAY_THUMB_WIDTH, animated: false });
          positioned.current = true;
        }}
        getItemLayout={(_, position) => ({
          index: position, length: REPLAY_THUMB_WIDTH, offset: inset + position * REPLAY_THUMB_WIDTH,
        })}
        onScroll={(event) => {
          if (!positioned.current) return;
          const position = Math.round(event.nativeEvent.contentOffset.x / REPLAY_THUMB_WIDTH);
          onSelect(Math.max(0, Math.min(position, frames.length - 1)));
        }}
        renderItem={({ item, index: position }) => (
          <Pressable accessibilityRole="button" accessibilityState={{ selected: position === index }}
            style={{ width: REPLAY_THUMB_WIDTH, paddingHorizontal: 3 }}
            accessibilityLabel={position ? `Step ${position}: ${actions[position - 1]}` : 'Starting screen'}
            onPress={() => {
              strip.current?.scrollToOffset({ offset: position * REPLAY_THUMB_WIDTH, animated: false });
              onSelect(position);
            }} testID={`Flows-Frame-${position}`}>
            <Stack surface={position === index ? 'accent' : 'raised'} radius="sm" gap="none">
              <View style={{ height: 68, margin: 2, borderRadius: 4, overflow: 'hidden' }}>
                {item.preview ? <Image source={{ uri: `${FLOW_REPORT_URL}previews/${item.preview}.webp` }}
                  style={{ width: '100%', height: '100%' }} resizeMode="cover" accessible={false} /> : null}
                <View style={{ position: 'absolute', left: 3, bottom: 3 }} pointerEvents="none">
                  <Stack surface="base" radius="sm" paddingX={4}>
                    <Text variant="small">{String(position).padStart(2, '0')}</Text>
                  </Stack>
                </View>
              </View>
            </Stack>
          </Pressable>
        )} />
      <View style={{ alignSelf: 'center', width: 18, marginTop: 4 }} pointerEvents="none">
        <Stack surface="accent" radius="sm">
          <View style={{ height: 3 }} />
        </Stack>
      </View>
    </View>
  );
}

function ReplayViewer({ fixture, fixtureId, path, onClose }: {
  fixture: FlowFixture; fixtureId: number; path: RecordedFlow; onClose: () => void;
}) {
  const { bottom } = useSafeAreaInsets();
  const [index, setIndex] = useState(1);
  const selectedIndex = useRef(index);
  const [before, setBefore] = useState(false);
  const [panel, setPanel] = useState<'replay' | 'screenshot' | 'fingerprint'>('replay');
  const frames = useMemo(() => [
    path.source,
    ...path.steps.map((edge) => fixture.screens[fixture.edges[edge]![2]]!),
  ], [fixture, path]);
  const edge = path.steps[index - 1];
  const transition = edge === undefined ? undefined : fixture.edges[edge];
  const frame = frames[index]!;
  const screen = before && transition ? fixture.screens[transition[0]]! : frame;
  const action = transition ? describeFlowAction(transition[1]) : 'Starting screen';
  const phase = transition ? before ? 'Before' : 'After' : 'Start';
  const select = (position: number) => {
    if (position === selectedIndex.current) return;
    selectedIndex.current = position;
    setIndex(position);
    setBefore(false);
    Logger.info('dashboards.flows.step_opened', { layout: 'storyboard', fixtureId, edge: path.steps[position - 1] });
  };

  return (
    <PageSheet open onOpenChange={(open) => {
      if (!open) onClose();
    }} testID="Flows-Storyboard" contentStyle={{ paddingHorizontal: 0 }}>
      <Stack fill surface="base">
        <View style={{ flexDirection: 'row', alignItems: 'center', minHeight: 52, paddingHorizontal: 12 }}>
          <View style={{ width: 76 }}>
            <Button label={panel === 'replay' ? 'Done' : 'Back'} emphasis="plain" size="regular"
              look={{ height: 44 }}
              testID={panel === 'replay' ? 'Flows-Replay-Close' : 'Flows-Replay-Back'}
              onPress={panel === 'replay' ? onClose : () => setPanel('replay')} />
          </View>
          <View style={{ flex: 1, minWidth: 0, alignItems: 'center' }}>
            <Text variant="strong" numberOfLines={1} testID="Flows-Replay-Title">
              {panel === 'replay' ? path.destination.name : screen.name}
            </Text>
          </View>
          <View style={{ width: 76 }} />
        </View>
        <Separator />
        {panel === 'fingerprint' ? (
          <ScrollView testID="Flows-FingerprintSheet" style={{ flex: 1 }}
            contentContainerStyle={{ paddingHorizontal: 16, paddingTop: 12, paddingBottom: Math.max(bottom, 16) }}>
            <Stack gap="md">
              {transition ? <Stack gap="xs">
                <Text variant="muted">Recorded action</Text>
                <Text>{transition[1]}</Text>
                <Stack gap="xs">
                  <Text variant="muted">Changed inputs</Text>
                  <Text>{flowFingerprintChanges(fixture.screens[transition[0]]!, frame).join(', ') || 'No component changes recorded'}</Text>
                </Stack>
              </Stack> : null}
              <Fingerprint screen={screen} />
            </Stack>
          </ScrollView>
        ) : panel === 'screenshot' ? (
          <ReplayImage key={screen.fingerprint} screen={screen} testID="Flows-LargeScreenshot" />
        ) : (
          <>
            <Pressable accessibilityRole="button" disabled={!screen.preview} style={{ flex: 1, minHeight: 128 }}
              accessibilityLabel={`Enlarge screenshot of ${screen.name}`} testID="Flows-EnlargeScreenshot"
              onPress={() => setPanel('screenshot')}>
              <ReplayImage key={screen.fingerprint} screen={screen} cropDeviceFrame testID="Flows-Screenshot" />
            </Pressable>
            <Separator />
            <Stack paddingY="sm" gap="sm" surface="group">
              <Row align="center" distribute="between" gap="sm" paddingX="md">
                <View style={{ flex: 1, minWidth: 0 }}>
                  <Text variant="strong" testID="Flows-CurrentAction" numberOfLines={2}>{action}</Text>
                </View>
                <Stack align="end" gap="none">
                  <Text variant="small" testID="Flows-StepCounter">{String(index).padStart(2, '0')} / {String(path.steps.length).padStart(2, '0')}</Text>
                  <Text variant="muted" testID="Flows-CaptureSide">{phase}</Text>
                </Stack>
              </Row>
              <ReplayFilmstrip frames={frames} actions={path.actions} index={index} onSelect={select} />
            </Stack>
            <Separator />
            <View style={{ flexDirection: 'row', gap: 12, paddingHorizontal: 16, paddingTop: 10, paddingBottom: Math.max(bottom, 24) }}>
              {transition ? <View style={{ flex: 1 }}>
                <Button label={before ? 'Show after' : 'Show before'} emphasis="outline" size="regular"
                  look={{ height: 44 }} onPress={() => setBefore(!before)} testID={before ? 'Flows-After' : 'Flows-Before'} />
              </View> : null}
              <View style={{ flex: 1 }}>
                <Button label="Inspect" emphasis="secondary" size="regular" look={{ height: 44 }} onPress={() => {
                  Logger.info('dashboards.flows.step_inspected', { layout: 'storyboard', fixtureId, edge });
                  setPanel('fingerprint');
                }} testID="Flows-InspectFingerprint" />
              </View>
            </View>
          </>
        )}
      </Stack>
    </PageSheet>
  );
}

// Browser recordings at this size include the device frame and its caption.
const BROWSER_PREVIEW = { width: 329, height: 720, left: 12, top: 64, contentWidth: 305, contentHeight: 604 };

function ReplayImage({ screen, testID, cropDeviceFrame = false }: {
  screen: FlowScreen; testID: string; cropDeviceFrame?: boolean;
}) {
  const [failed, setFailed] = useState(false);
  const [framed, setFramed] = useState(false);
  const [available, setAvailable] = useState({ width: 0, height: 0 });
  const image = BROWSER_PREVIEW;
  const scale = Math.min(available.width / image.contentWidth, available.height / image.contentHeight);
  const crop = cropDeviceFrame && framed && scale > 0;
  return (
    <View style={{ flex: 1, marginHorizontal: 12, alignItems: 'center', justifyContent: 'center' }}
      onLayout={({ nativeEvent: { layout: { width, height } } }) => setAvailable({ width, height })}>
      {screen.preview && !failed ? (
        <View style={crop ? { width: image.contentWidth * scale, height: image.contentHeight * scale, overflow: 'hidden' } : { width: '100%', height: '100%' }}>
          <Image source={{ uri: `${FLOW_REPORT_URL}previews/${screen.preview}.webp` }}
            style={crop ? {
              position: 'absolute', width: image.width * scale, height: image.height * scale,
              left: -image.left * scale, top: -image.top * scale,
            } : { width: '100%', height: '100%' }}
            resizeMode={crop ? 'stretch' : 'contain'}
            onLoad={({ nativeEvent: { source: { width, height } } }) => {
              setFramed(screen.platform === 'browser' && width === image.width && height === image.height);
            }}
            onError={() => setFailed(true)} testID={testID} />
        </View>
      ) : <Text variant="muted">{failed ? 'Screenshot could not load' : 'No screenshot saved for this screen'}</Text>}
    </View>
  );
}

function VisualTimeline({ fixture, fixtureId, steps }: { fixture: FlowFixture; fixtureId: number; steps: number[] }) {
  const [limit, setLimit] = useState(6);
  return (
    <Stack gap="lg" testID="Flows-Timeline">
      <ScreenPreview screen={fixture.screens[fixture.edges[steps[0]!]![0]]!} height={260} />
      {steps.slice(0, limit).map((edge, index) => (
        <Stack key={index} gap="sm" padding="md" surface="group" radius="lg" testID={`Flows-TimelineStep-${index + 1}`}>
          <Text variant="muted">Step {index + 1}</Text>
          <RecordedStep fixture={fixture} fixtureId={fixtureId} edge={edge} layout="timeline" />
        </Stack>
      ))}
      {steps.length > limit ? <Button label="Show more steps" onPress={() => setLimit(limit + 6)} /> : null}
    </Stack>
  );
}

function RecordedStep({ fixture, fixtureId, edge, layout }: {
  fixture: FlowFixture; fixtureId: number; edge: number; layout: FlowLayout;
}) {
  const [from, label, to] = fixture.edges[edge]!;
  return <StepDetail label={label} source={fixture.screens[from]!} destination={fixture.screens[to]!}
    onInspect={() => Logger.info('dashboards.flows.step_inspected', { layout, fixtureId, edge })} />;
}

function StepDetail({ label, source, destination, onInspect }: { label: string; source: FlowScreen; destination: FlowScreen; onInspect: () => void }) {
  const [before, setBefore] = useState(false);
  const [details, setDetails] = useState(false);
  const changes = flowFingerprintChanges(source, destination);
  const screen = before ? source : destination;
  return (
    <Stack gap="sm">
      <Text variant="large" testID="Flows-CurrentAction">{describeFlowAction(label)}</Text>
      <Row align="center" gap="sm" wrap>
        <Button label="Before" size="regular" selected={before} onPress={() => setBefore(true)} testID="Flows-Before" />
        <Button label="After" size="regular" selected={!before} onPress={() => setBefore(false)} testID="Flows-After" />
        <Button label="Fingerprint" size="regular" emphasis="outline" onPress={() => { onInspect(); setDetails(true); }} testID="Flows-InspectFingerprint" />
      </Row>
      <ScreenPreview key={screen.fingerprint} screen={screen} />
      <Text variant="muted" testID="Flows-StepChange">{source.fingerprint === destination.fingerprint ? 'Same screen fingerprint' : changes.length ? `Changed: ${changes.join(', ')}` : 'Screen fingerprint changed'}</Text>
      <FlowSheet testID="Flows-FingerprintSheet" open={details} title={screen.name} onClose={() => setDetails(false)}>
        <Text variant="muted">Recorded action</Text>
        <Text>{label}</Text>
        <Fingerprint screen={screen} />
      </FlowSheet>
    </Stack>
  );
}

function ScreenPreview({ screen, height = 340 }: { screen: FlowScreen; height?: number }) {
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
          <Image key={attempt} source={{ uri }} style={{ width: '100%', height }} resizeMode="contain"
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
      <SelectableText selectable testID="Flows-FingerprintHash">{screen.fingerprint}</SelectableText>
      <Badge label={screen.match ? 'Verified from saved inputs' : 'Partial input reconstruction'} tone="muted" />
      {fields.map(([name, value]) => <Stack key={name}><Text variant="muted">{name}</Text><Text>{value}</Text></Stack>)}
      <Text variant="muted">SHA-256 of the platform, screen identity, normalized visible hierarchy, and sorted action keys. Screenshots are linked separately.</Text>
    </Stack>
  );
}

function Connections({ fixture, fixtureId }: { fixture: FlowFixture; fixtureId: number }) {
  const [trail, setTrail] = useState<number[]>([]);
  const [before, setBefore] = useState(false);
  const [details, setDetails] = useState(false);
  const [limit, setLimit] = useState(PAGE_SIZE);
  const latest = trail[trail.length - 1];
  const transition = latest === undefined ? undefined : fixture.edges[latest];
  const focus = transition?.[2] ?? fixture.start;
  const screen = fixture.screens[before ? transition?.[0] ?? focus : focus]!;
  const outgoing = useMemo(() => fixture.edges.flatMap(([from, action, to], edge) =>
    from === focus ? [{ action, to, edge }] : []), [fixture, focus]);
  const choose = (edge: number) => {
    setTrail((previous) => [...previous, edge]);
    setBefore(false);
    setLimit(PAGE_SIZE);
    Logger.info('dashboards.flows.step_opened', { layout: 'branches', fixtureId, edge });
  };
  return (
    <Stack gap="sm" testID="Flows-Connections">
      <Row align="center" gap="sm" wrap>
        <Button label="Previous screen" size="regular" disabled={!trail.length}
          onPress={() => { setTrail(trail.slice(0, -1)); setBefore(false); setLimit(PAGE_SIZE); }} testID="Flows-BranchBack" />
        <Button label="Start over" size="regular" disabled={!trail.length}
          onPress={() => { setTrail([]); setBefore(false); setLimit(PAGE_SIZE); }} />
      </Row>
      <Text variant="heading" testID="Flows-BranchScreen">{fixture.screens[focus]!.name}</Text>
      {transition ? <Text variant="muted" testID="Flows-BranchAction">{describeFlowAction(transition[1])}</Text> : null}
      <Row align="center" gap="sm" wrap>
        {transition ? <>
          <Button label="Before" size="regular" selected={before} onPress={() => setBefore(true)} testID="Flows-Before" />
          <Button label="After" size="regular" selected={!before} onPress={() => setBefore(false)} testID="Flows-After" />
        </> : null}
        <Button label="Fingerprint" size="regular" emphasis="outline" onPress={() => {
          Logger.info('dashboards.flows.step_inspected', { layout: 'branches', fixtureId, edge: latest });
          setDetails(true);
        }} testID="Flows-InspectFingerprint" />
      </Row>
      <ScreenPreview key={screen.fingerprint} screen={screen} height={224} />
      <Text variant="heading">What can happen next?</Text>
      {!outgoing.length ? <Text variant="muted">No further actions were recorded from this screen.</Text> : null}
      <InsetGroup testID="Flows-Outgoing">
        {outgoing.slice(0, limit).map(({ action, to, edge }) => (
          <FlowRow key={edge} testID={`Flows-Branch-${edge}`} title={describeFlowAction(action)}
            subtitle={to === focus ? `Stayed on ${fixture.screens[to]!.name}` : fixture.screens[to]!.name}
            onPress={() => choose(edge)} chevron />
        ))}
      </InsetGroup>
      {outgoing.length > limit ? <Button label="Show more actions" onPress={() => setLimit(limit + PAGE_SIZE)} /> : null}
      <FlowSheet testID="Flows-FingerprintSheet" open={details} title={screen.name} onClose={() => setDetails(false)}>
        {transition ? <><Text variant="muted">Recorded action</Text><Text>{transition[1]}</Text></> : null}
        <Fingerprint screen={screen} />
      </FlowSheet>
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
