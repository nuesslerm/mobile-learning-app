import type { ChipProps, RangePillsProps, SegmentedControlProps, SwitchProps, TabsProps, TextFieldProps } from '../../../ports/Controls';
import { useSkin } from '../../SkinContext';
import { fill, states } from './basicStates';

const noop = () => undefined;

type Field = Omit<TextFieldProps, 'onChangeText'>;

function TextFieldState(props: Field) {
  const skin = useSkin();
  return <skin.TextField {...props} onChangeText={noop} />;
}

export const TEXT_FIELD_STATES = fill(
  states<Field>(TextFieldState, [
    { id: 'empty', label: 'Your name', placeholder: 'Ada Lovelace', value: '' },
    { id: 'filled', label: 'Your name', placeholder: 'Ada Lovelace', value: 'Grace Hopper' },
    { id: 'plain', placeholder: 'Search problems', accessibilityLabel: 'Search problems', value: '' },
    { id: 'secure', label: 'Pairing code', value: 'two-sum-42', secure: true },
  ]),
);

type Toggle = Pick<SwitchProps, 'value' | 'disabled'>;

function SwitchState(props: Toggle) {
  const skin = useSkin();
  return <skin.Switch {...props} onValueChange={noop} accessibilityLabel="Notifications" />;
}

export const SWITCH_STATES = states<Toggle>(SwitchState, [
  { id: 'on', value: true },
  { id: 'off', value: false },
  { id: 'disabled', value: false, disabled: true },
]);

const MODES = [
  { value: 'build', label: 'Build' },
  { value: 'plan', label: 'Plan' },
];

const SCHEMES = [
  { value: 'system', label: 'System' },
  { value: 'light', label: 'Light' },
  { value: 'dark', label: 'Dark' },
];

const TOGGLE = [
  { value: 'off', label: 'Off' },
  { value: 'on', label: 'On' },
];

type Segments = Pick<SegmentedControlProps, 'variant' | 'tone' | 'density' | 'size'> & Partial<Pick<SegmentedControlProps, 'options' | 'value'>>;

function SegmentedControlState(props: Segments) {
  const skin = useSkin();
  return <skin.SegmentedControl options={MODES} value="build" {...props} onChange={noop} />;
}

export const SEGMENTED_CONTROL_STATES = fill(
  states<Segments>(SegmentedControlState, [
    { id: 'filled' },
    { id: 'thumb', variant: 'thumb' },
    { id: 'neutral', tone: 'neutral' },
    { id: 'dense', density: 'compact' },
    { id: 'compact', size: 'compact' },
    { id: 'three', options: SCHEMES, value: 'dark' },
    { id: 'second', options: TOGGLE, value: 'on' },
  ]),
);

type Pill = Omit<ChipProps, 'label' | 'onPress'>;

function ChipState(props: Pill) {
  const skin = useSkin();
  return <skin.Chip label="Build" {...props} onPress={noop} />;
}

export const CHIP_STATES = states<Pill>(ChipState, [
  { id: 'default' },
  { id: 'selected', selected: true },
  { id: 'with-icon', icon: 'code' },
  { id: 'selected-with-icon', icon: 'code', selected: true },
  { id: 'small', size: 'sm' },
  { id: 'strong', strong: true },
]);

const RANGES = [
  { value: '1d', label: '1D' },
  { value: '1w', label: '1W' },
  { value: '1m', label: '1M' },
  { value: '3m', label: '3M' },
];

type Range = Pick<RangePillsProps, 'value'>;

function RangePillsState(props: Range) {
  const skin = useSkin();
  return <skin.RangePills {...props} options={RANGES} onChange={noop} accessibilityLabel="Time range" />;
}

export const RANGE_PILLS_STATES = states<Range>(RangePillsState, [
  { id: 'picked', value: '1w' },
  { id: 'none', value: null },
]);

const SECTIONS = [
  { value: 'changes', label: 'Changes' },
  { value: 'history', label: 'History' },
  { value: 'files', label: 'Files' },
];

const REPORTS = [
  { value: 'perf', label: 'Perf' },
  { value: 'ci', label: 'CI' },
  { value: 'tests', label: 'Tests' },
  { value: 'traces', label: 'Traces' },
  { value: 'flows', label: 'Flows' },
];

type Bar = Pick<TabsProps, 'variant'> & { tabs?: typeof SECTIONS; open?: number };

function TabsState({ tabs = SECTIONS, open = 0, ...props }: Bar) {
  const skin = useSkin();
  return <skin.Tabs {...props} tabs={tabs} value={tabs[open].value} onValueChange={noop} />;
}

export const TABS_STATES = fill(
  states<Bar>(TabsState, [
    { id: 'track' },
    { id: 'underline', variant: 'underline' },
    { id: 'five', variant: 'underline', tabs: REPORTS },
    { id: 'second', variant: 'underline', open: 1 },
    { id: 'third', variant: 'underline', open: 2 },
  ]),
);
