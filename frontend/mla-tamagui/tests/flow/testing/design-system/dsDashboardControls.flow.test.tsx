import { act, flowSkin, renderScreen, screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { OrcaThemeProvider } from '@lib/orca-skin';
import { RnThemeProvider } from '@lib/rn-skin';
import { ShadcnThemeProvider } from '@lib/shadcn-skin';
import { ActiveSkinThemeProvider, SkinThemeBoundary } from '@lib/skin';
import { BarChart, LineChart, RangePills, SegmentedControl, Sparkline, Tabs } from '@lib/skin/ui';
import { TamaguiThemeProvider } from '@lib/tamagui-skin';
import { useState, type ReactElement } from 'react';
import { describe, expect, it } from 'vitest';

const themeProviderFor = { tamagui: TamaguiThemeProvider, orca: OrcaThemeProvider, rn: RnThemeProvider, shadcn: ShadcnThemeProvider } as const;

const SECTIONS = [{ value: 'perf', label: 'Perf' }, { value: 'ci', label: 'CI' }];
const RANGES = [{ value: '1d', label: '1D' }, { value: '1w', label: '1W' }, { value: 'all', label: 'All' }];
const ms = (v: number) => `${v.toFixed(1)} ms`;

/** The skin's theme the app root would mount, so the charts read the skin's colors. */
function render(ui: ReactElement) {
  return renderScreen(
    <ActiveSkinThemeProvider value={themeProviderFor[flowSkin]}>
      <SkinThemeBoundary>{ui}</SkinThemeBoundary>
    </ActiveSkinThemeProvider>,
  );
}

function Controls({ seen }: { seen: string[] }) {
  const [section, setSection] = useState('perf');
  const [range, setRange] = useState<string | null>('all');
  const [sort, setSort] = useState('change');
  return (
    <>
      <Tabs variant="underline" tabs={SECTIONS} value={section} onValueChange={(v) => { seen.push(`tab:${v}`); setSection(v); }} testID="Sections" />
      <RangePills options={RANGES} value={range} onChange={(v) => { seen.push(`range:${v}`); setRange(v); }} accessibilityLabel="Time range" testID="Ranges" />
      <SegmentedControl size="compact" options={[{ value: 'change', label: 'Change' }, { value: 'p95', label: 'p95' }]} value={sort} onChange={(v) => { seen.push(`sort:${v}`); setSort(v); }} testID="Sort" />
    </>
  );
}

describe(`Dashboard controls through the skin port (${flowSkin})`, () => {
  it('Given underline tabs on Perf, When CI is tapped, Then CI is the selected tab and Perf is not', async () => {
    const seen: string[] = [];
    render(<Controls seen={seen} />);
    expect(screen.getByTestId('Sections-perf').getAttribute('aria-selected')).toBe('true');

    await userEvent.click(screen.getByTestId('Sections-ci'));

    await waitFor(() => expect(screen.getByTestId('Sections-ci').getAttribute('aria-selected')).toBe('true'));
    expect(screen.getByTestId('Sections-perf').getAttribute('aria-selected')).toBe('false');
    expect(seen).toEqual(['tab:ci']);
  });

  it('Given range pills with All picked, When 1W is tapped and then tapped again, Then 1W is the one checked radio and the change was reported once', async () => {
    const seen: string[] = [];
    render(<Controls seen={seen} />);
    expect(screen.getByTestId('Ranges-all').getAttribute('aria-checked')).toBe('true');

    await userEvent.click(screen.getByTestId('Ranges-1w'));
    await userEvent.click(screen.getByTestId('Ranges-1w'));

    await waitFor(() => expect(screen.getByTestId('Ranges-1w').getAttribute('aria-checked')).toBe('true'));
    expect(screen.getByTestId('Ranges-all').getAttribute('aria-checked')).toBe('false');
    expect(seen).toEqual(['range:1w']);
  });

  it('Given a compact segmented control, When p95 is tapped, Then it is the selected tab and the labels read as tabs, not radios', async () => {
    const seen: string[] = [];
    render(<Controls seen={seen} />);

    await userEvent.click(screen.getByTestId('Sort-p95'));

    await waitFor(() => expect(screen.getByTestId('Sort-p95').getAttribute('aria-selected')).toBe('true'));
    expect(seen).toEqual(['sort:p95']);
  });
});

describe(`Charts through the skin port (${flowSkin})`, () => {
  const DATA = [12, 18, 15, 22].map((value, i) => ({ value, label: `Run ${i + 1}` }));

  it('Given a line chart with a header, a rule and a band, When it renders, Then it shows the value, the delta, the labelled rule, a point per value, the axis labels and the summary', () => {
    render(<LineChart data={DATA} header={{ title: 'Frame time', value: '16.8 ms', delta: { label: '+4%' } }} formatValue={ms} thresholds={[{ value: 16.7, label: '60 Hz' }]} band={{ low: 14, high: 19 }} fromZero summary="4 runs" testID="Line" />);

    expect(screen.getByTestId('Line-Value').textContent).toBe('16.8 ms');
    expect(screen.getByTestId('Line-Delta').textContent).toBe('+4%');
    expect(screen.getByTestId('Line-Threshold-0').textContent).toBe('60 Hz · 16.7 ms');
    expect(screen.getAllByTestId(/^Line-Point-\d$/)).toHaveLength(4);
    expect(screen.getByText('20.0 ms')).toBeTruthy();
    // the line joins its four values: three strokes, round where they meet
    expect(screen.getByTestId('Line').querySelectorAll('line[stroke-linecap="round"]')).toHaveLength(3);
    expect(screen.getByTestId('Line-Summary').textContent).toBe('4 runs');
  });

  it('Given a line chart, When the second point is pressed and the plot takes the right arrow, Then the readout follows from 18.0 to 15.0 ms with the point label under it', async () => {
    render(<LineChart data={DATA} header={{ value: '16.8 ms' }} formatValue={ms} testID="Line" />);

    await userEvent.click(screen.getByTestId('Line-Point-1'));
    await waitFor(() => expect(screen.getByTestId('Line-Readout').textContent).toBe('18.0 ms'));
    expect(screen.getByTestId('Line-Header').textContent).toContain('Run 2');

    act(() => screen.getByTestId('Line-Plot').focus());
    await userEvent.keyboard('{ArrowRight}');

    await waitFor(() => expect(screen.getByTestId('Line-Readout').textContent).toBe('15.0 ms'));
  });

  it('Given a bar chart without a header, When a bar is hovered and then pressed, Then the readout names the bar, its onPress runs and the readout clears', async () => {
    const pressed: string[] = [];
    render(<BarChart data={DATA.map((d) => ({ ...d, onPress: () => pressed.push(d.label) }))} formatValue={ms} testID="Bars" />);
    expect(screen.getByTestId('Bars-Summary').textContent).toBe('4 bars, from 12.0 ms to 22.0 ms; low 12.0 ms, high 22.0 ms.');

    await userEvent.hover(screen.getByTestId('Bars-Bar-3'));
    await waitFor(() => expect(screen.getByTestId('Bars-Readout').textContent).toBe('Run 4 · 22.0 ms'));

    await userEvent.click(screen.getByTestId('Bars-Bar-3'));

    expect(pressed).toEqual(['Run 4']);
    await waitFor(() => expect(screen.queryByTestId('Bars-Readout')).toBeNull());
  });

  it('Given no data, When a chart renders, Then it shows its empty label instead of a plot', () => {
    render(<LineChart data={[]} emptyLabel="No run in this window." testID="Line" />);

    expect(screen.getByTestId('Line-Empty-Text').textContent).toBe('No run in this window.');
    expect(screen.queryByTestId('Line-Plot')).toBeNull();
  });

  it('Given a sparkline, When it renders, Then it draws its line and reads its label aloud', () => {
    render(<Sparkline values={[3, 5, 4, 6]} accessibilityLabel="Build time over 4 runs" testID="Spark" />);

    // the line joins its four values: three strokes, round where they meet
    expect(screen.getByTestId('Spark').querySelectorAll('line[stroke-linecap="round"]')).toHaveLength(3);
    expect(screen.getByLabelText('Build time over 4 runs')).toBeTruthy();
  });
});
