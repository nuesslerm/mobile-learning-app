import { View } from 'react-native';

import type { CardProps, InsetGroupProps, ListItemProps } from '../../../ports/Surfaces';
import { useSkin } from '../../SkinContext';
import { stateItem } from '../stateItem';
import { fill, states } from './basicStates';

const noop = () => undefined;

type Tone = Pick<CardProps, 'tone'>;

function CardState(props: Tone) {
  const skin = useSkin();
  return (
    <skin.Card {...props}>
      <View testID="DsSlot" style={{ gap: 8 }}>
        <skin.Text variant="strong">Two Sum</skin.Text>
        <skin.Text variant="muted">Solved in 4 minutes</skin.Text>
      </View>
    </skin.Card>
  );
}

export const CARD_STATES = fill(
  states<Tone>(CardState, [
    { id: 'default' },
    { id: 'accent', tone: 'accent' },
    { id: 'danger', tone: 'danger' },
    { id: 'warning', tone: 'warning' },
  ]),
);

function StatTileState() {
  const skin = useSkin();
  return <skin.StatTile icon="rocket" value="98%" label="Tests passing" />;
}

export const STAT_TILE_STATES = states<object>(StatTileState, [{ id: 'default' }]);

type Line = Omit<ListItemProps, 'children' | 'testID'>;

function ListItemState(props: Line) {
  const skin = useSkin();
  return (
    <skin.ListItem {...props} testID="ShowcaseListItem">
      <skin.Text>Settings</skin.Text>
    </skin.ListItem>
  );
}

/** A settings row: what it is, what it is set to, and that it opens. */
function ListItemSetting() {
  const skin = useSkin();
  return (
    <skin.ListItem variant="grouped" showChevron onPress={noop} accessibilityLabel="Appearance" testID="ShowcaseListItem">
      <skin.Row gap="md" align="center">
        <View testID="DsIconSlot">
          <skin.Icon name="palette" size={18} tone="muted" />
        </View>
        <skin.Text grow>Appearance</skin.Text>
        <skin.Text tone="muted">System</skin.Text>
      </skin.Row>
    </skin.ListItem>
  );
}

export const ListItemItem = stateItem(
  { id: 'list-item', group: 'surfaces', title: 'ListItem' },
  fill([
    ...states<Line>(ListItemState, [
      { id: 'standalone' },
      { id: 'opens', showChevron: true, onPress: noop, accessibilityLabel: 'Settings' },
      { id: 'selected', selected: true, onPress: noop, accessibilityLabel: 'Settings' },
      { id: 'disabled', disabled: true, onPress: noop, accessibilityLabel: 'Settings' },
      { id: 'grouped', variant: 'grouped' },
    ]),
    { id: 'setting', Component: ListItemSetting },
  ]),
);

type Group = Omit<InsetGroupProps, 'children' | 'testID'>;

function InsetGroupState(props: Group) {
  const skin = useSkin();
  return (
    <skin.InsetGroup {...props} testID="ShowcaseInsetGroup">
      <skin.ListItem variant="grouped" testID="ShowcaseInsetGroupFirst">
        <skin.Text>Appearance</skin.Text>
      </skin.ListItem>
      <skin.ListItem variant="grouped" testID="ShowcaseInsetGroupSecond">
        <skin.Text>Notifications</skin.Text>
      </skin.ListItem>
    </skin.InsetGroup>
  );
}

/** A group that takes rows of its own: `DsSlot` marks where a design file puts them. */
function InsetGroupSlot() {
  const skin = useSkin();
  return (
    <skin.InsetGroup testID="ShowcaseInsetGroup">
      <View testID="DsSlot">
        <skin.ListItem variant="grouped" testID="ShowcaseInsetGroupFirst">
          <skin.Text>Row</skin.Text>
        </skin.ListItem>
      </View>
    </skin.InsetGroup>
  );
}

export const InsetGroupItem = stateItem(
  { id: 'inset-group', group: 'surfaces', title: 'InsetGroup' },
  fill([
    ...states<Group>(InsetGroupState, [
      { id: 'solid' },
      { id: 'transparent', surface: 'transparent' },
      { id: 'flush', inset: false },
      { id: 'indented-lines', separatorInset: 44 },
    ]),
    { id: 'slot', Component: InsetGroupSlot },
  ]),
);
