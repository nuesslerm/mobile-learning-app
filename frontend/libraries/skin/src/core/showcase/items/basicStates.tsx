import type { ComponentType } from 'react';

import type { BadgeProps, ButtonProps, IconButtonProps } from '../../../ports/Controls';
import type { TextProps } from '../../../ports/Layout';
import { useSkin } from '../../SkinContext';
import type { ShowcaseState } from '../catalog';
import { stateItem } from '../stateItem';

const noop = () => undefined;

/** The same states, each taking the width it is given. */
export const fill = (all: readonly ShowcaseState[]): readonly ShowcaseState[] => all.map((state) => ({ ...state, width: 'fill' }));

/** One state per set of props of the same view. */
export function states<Props extends object>(View: ComponentType<Props>, all: readonly (Props & { id: string })[]): readonly ShowcaseState[] {
  return all.map(({ id, ...props }) => ({ id, Component: () => <View {...(props as unknown as Props)} /> }));
}

function TextState(props: TextProps) {
  const skin = useSkin();
  return <skin.Text {...props}>Ready to review</skin.Text>;
}

export const TEXT_STATES = states<TextProps>(TextState, [
  { id: 'title', variant: 'title' },
  { id: 'heading', variant: 'heading' },
  { id: 'large', variant: 'large' },
  { id: 'body', variant: 'body' },
  { id: 'strong', variant: 'strong' },
  { id: 'muted', variant: 'muted' },
  { id: 'small', variant: 'small' },
  { id: 'code', variant: 'code' },
  { id: 'danger', tone: 'danger' },
]);

function BadgeState(props: Omit<BadgeProps, 'label'>) {
  const skin = useSkin();
  return <skin.Badge label="Label" {...props} />;
}

export const BADGE_STATES = states<Omit<BadgeProps, 'label'>>(BadgeState, [
  { id: 'neutral' },
  { id: 'accent', tone: 'accent' },
  { id: 'muted', tone: 'muted' },
  { id: 'success', tone: 'success' },
  { id: 'warning', tone: 'warning' },
  { id: 'danger', tone: 'danger' },
  { id: 'outline', tone: 'outline' },
]);

type ButtonState = Omit<ButtonProps, 'label' | 'onPress'>;

function ButtonStateView(props: ButtonState) {
  const skin = useSkin();
  return <skin.Button label="Continue" onPress={noop} {...props} />;
}

export const BUTTON_STATES = states<ButtonState>(ButtonStateView, [
  { id: 'primary', emphasis: 'primary' },
  { id: 'with-icon', icon: 'rocket' },
  { id: 'secondary', emphasis: 'secondary' },
  { id: 'outline', emphasis: 'outline' },
  { id: 'plain', emphasis: 'plain' },
  { id: 'success', emphasis: 'success' },
  { id: 'danger', tone: 'danger' },
  { id: 'pill', shape: 'pill' },
  { id: 'compact', size: 'compact' },
  { id: 'selected', selected: true },
  { id: 'disabled', disabled: true },
]);

type IconButtonState = Omit<IconButtonProps, 'icon' | 'accessibilityLabel' | 'onPress'>;

function IconButtonStateView(props: IconButtonState) {
  const skin = useSkin();
  return <skin.IconButton icon="settings" accessibilityLabel="Settings" onPress={noop} {...props} />;
}

export const ICON_BUTTON_STATES = states<IconButtonState>(IconButtonStateView, [
  { id: 'ghost' },
  { id: 'outline', variant: 'outline' },
  { id: 'primary', variant: 'primary' },
  { id: 'secondary', variant: 'secondary' },
  { id: 'danger', tone: 'danger' },
  { id: 'small', size: 'sm' },
  { id: 'disabled', disabled: true },
]);

function SeparatorDefault() {
  const skin = useSkin();
  return <skin.Separator />;
}

export const SEPARATOR_STATES: readonly ShowcaseState[] = [{ id: 'default', Component: SeparatorDefault, width: 'fill' }];

function SpinnerSmall() {
  const skin = useSkin();
  return <skin.Spinner size="small" accessibilityLabel="Loading" />;
}

function SpinnerLarge() {
  const skin = useSkin();
  return <skin.Spinner size="large" accessibilityLabel="Loading" />;
}

export const SPINNER_STATES: readonly ShowcaseState[] = [
  { id: 'small', Component: SpinnerSmall },
  { id: 'large', Component: SpinnerLarge },
];

function RowDefault() {
  const skin = useSkin();
  return (
    <skin.Row gap="sm" align="center">
      <skin.Badge label="One" />
      <skin.Badge label="Two" />
      <skin.Badge label="Three" />
    </skin.Row>
  );
}

function RowSpread() {
  const skin = useSkin();
  return (
    <skin.Row justify="between" align="center" surface="raised" radius="md" padding="md" bordered>
      <skin.Text variant="strong">Sessions</skin.Text>
      <skin.Badge label="3" tone="accent" />
    </skin.Row>
  );
}

export const RowItem = stateItem({ id: 'row', group: 'basics', title: 'Row' }, [
  { id: 'default', Component: RowDefault },
  { id: 'spread', Component: RowSpread, width: 'fill' },
]);

function StackDefault() {
  const skin = useSkin();
  return (
    <skin.Stack gap="xs">
      <skin.Text variant="strong">Two Sum</skin.Text>
      <skin.Text variant="muted">Arrays and hashing</skin.Text>
    </skin.Stack>
  );
}

function StackRaised() {
  const skin = useSkin();
  return (
    <skin.Stack gap="xs" surface="raised" radius="md" padding="md" bordered>
      <skin.Text variant="strong">Two Sum</skin.Text>
      <skin.Text variant="muted">Arrays and hashing</skin.Text>
    </skin.Stack>
  );
}

export const StackItem = stateItem({ id: 'stack', group: 'basics', title: 'Stack' }, [
  { id: 'default', Component: StackDefault },
  { id: 'raised', Component: StackRaised, width: 'fill' },
]);
