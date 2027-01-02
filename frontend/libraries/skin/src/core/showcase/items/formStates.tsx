import type { TextareaProps, ToggleGroupProps } from '../../../ports/Controls';
import type { ProgressBarProps } from '../../../ports/Layout';
import type { AdmonitionProps, CardContentProps } from '../../../ports/Surfaces';
import { useSkin } from '../../SkinContext';
import { useSkinTheme } from '../../SkinThemeContext';
import { stateItem } from '../stateItem';
import { fill, states } from './basicStates';

const noop = () => undefined;

type Answer = { value: string };

function PlacedInputState({ value }: Answer) {
  const skin = useSkin();
  const colors = useSkinTheme().compact;
  return (
    <skin.PlacedInput
      accessibilityLabel="List name"
      placeholder="Enter a list name"
      placeholderTextColor={colors.muted}
      value={value}
      onChangeText={noop}
      style={{ height: 44, paddingHorizontal: 12, borderWidth: 1, borderRadius: 10, fontSize: 16, color: colors.foreground, borderColor: colors.line }}
      testID="ShowcasePlacedInput"
    />
  );
}

export const PlacedInputItem = stateItem(
  { id: 'placed-input', group: 'inputs', title: 'PlacedInput' },
  fill(
    states<Answer>(PlacedInputState, [
      { id: 'empty', value: '' },
      { id: 'filled', value: 'Graph problems' },
    ]),
  ),
);

type Area = Pick<TextareaProps, 'value' | 'disabled'>;

function TextareaState(props: Area) {
  const skin = useSkin();
  return <skin.Textarea {...props} onChangeText={noop} placeholder="Describe your approach" accessibilityLabel="Notes" rows={3} testID="ShowcaseTextarea" />;
}

export const TextareaItem = stateItem(
  { id: 'textarea', group: 'inputs', title: 'Textarea' },
  fill(
    states<Area>(TextareaState, [
      { id: 'empty', value: '' },
      { id: 'filled', value: 'Keep a map from each value to its index.' },
      { id: 'disabled', value: 'Keep a map from each value to its index.', disabled: true },
    ]),
  ),
);

const SPANS = [
  { value: 'day', label: 'Day' },
  { value: 'week', label: 'Week' },
  { value: 'month', label: 'Month' },
];

type Span = Pick<ToggleGroupProps, 'value' | 'size'>;

function ToggleGroupState(props: Span) {
  const skin = useSkin();
  return <skin.ToggleGroup {...props} options={SPANS} onValueChange={noop} testID="ShowcaseToggleGroup" />;
}

export const ToggleGroupItem = stateItem(
  { id: 'toggle-group', group: 'inputs', title: 'ToggleGroup' },
  states<Span>(ToggleGroupState, [
    { id: 'first-chosen', value: 'day' },
    { id: 'second-chosen', value: 'week' },
    { id: 'small', value: 'day', size: 'sm' },
  ]),
);

type Progress = Pick<ProgressBarProps, 'ratio'>;

function ProgressBarState(props: Progress) {
  const skin = useSkin();
  return <skin.ProgressBar {...props} testID="ShowcaseProgressBar" />;
}

export const ProgressBarItem = stateItem(
  { id: 'progress-bar', group: 'surfaces', title: 'ProgressBar' },
  fill(
    states<Progress>(ProgressBarState, [
      { id: 'empty', ratio: 0 },
      { id: 'half', ratio: 0.5 },
      { id: 'full', ratio: 1 },
    ]),
  ),
);

function NoticeState() {
  const skin = useSkin();
  return <skin.Notice title="The agent is offline" detail="Pair this phone with your computer to start a session." actionLabel="Pair now" onAction={noop} />;
}

export const NoticeItem = stateItem({ id: 'notice', group: 'surfaces', title: 'Notice' }, fill(states<object>(NoticeState, [{ id: 'default' }])));

type Note = Pick<AdmonitionProps, 'variant' | 'title'>;

function AdmonitionState(props: Note) {
  const skin = useSkin();
  return (
    <skin.Admonition {...props} testID="ShowcaseAdmonition">
      One pass over the array is enough.
    </skin.Admonition>
  );
}

export const AdmonitionItem = stateItem(
  { id: 'admonition', group: 'surfaces', title: 'Admonition' },
  fill(
    states<Note>(AdmonitionState, [
      { id: 'info', variant: 'info', title: 'Hint' },
      { id: 'success', variant: 'success', title: 'Accepted' },
      { id: 'warning', variant: 'warning', title: 'Slow' },
      { id: 'error', variant: 'error', title: 'Wrong answer' },
      { id: 'untitled', variant: 'info' },
    ]),
  ),
);

function CardHeaderState({ detail }: { detail?: string }) {
  const skin = useSkin();
  return (
    <skin.CardHeader>
      <skin.Text variant="large">Runs per day</skin.Text>
      {detail ? <skin.Text variant="muted">{detail}</skin.Text> : null}
    </skin.CardHeader>
  );
}

export const CardHeaderItem = stateItem(
  { id: 'card-header', group: 'surfaces', title: 'CardHeader' },
  fill(
    states<{ detail?: string }>(CardHeaderState, [
      { id: 'title' },
      { id: 'title-and-detail', detail: 'The last seven days' },
    ]),
  ),
);

type Body = Pick<CardContentProps, 'gap'>;

function CardContentState(props: Body) {
  const skin = useSkin();
  return (
    <skin.CardContent {...props}>
      <skin.Text>Two Sum</skin.Text>
      <skin.Text variant="muted">Solved in 4 minutes</skin.Text>
    </skin.CardContent>
  );
}

export const CardContentItem = stateItem(
  { id: 'card-content', group: 'surfaces', title: 'CardContent' },
  fill(
    states<Body>(CardContentState, [
      { id: 'default' },
      { id: 'tight', gap: 'xs' },
      { id: 'loose', gap: 'md' },
    ]),
  ),
);
