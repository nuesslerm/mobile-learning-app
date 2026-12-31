import { StyleSheet, View } from 'react-native';

import type { ScreenHeaderAction, ScreenHeaderProps } from '../../../ports/Chrome';
import type { HeaderActionSpec, HeaderMenuSpec, ScreenHeaderSpec } from '../../../ports/Menu';
import { useSkin } from '../../SkinContext';
import { useSkinTheme } from '../../SkinThemeContext';
import { stateItem } from '../stateItem';
import { fill, states } from './basicStates';

const noop = () => undefined;

const SEARCH: ScreenHeaderAction = { icon: 'search', accessibilityLabel: 'Search', onPress: noop, testID: 'ShowcaseScreenHeader-Search' };
const ADD: ScreenHeaderAction = { icon: 'plus', accessibilityLabel: 'New list', onPress: noop, testID: 'ShowcaseScreenHeader-Add' };

type Bar = Omit<ScreenHeaderProps, 'title' | 'testID'>;

function ScreenHeaderState(props: Bar) {
  const skin = useSkin();
  return <skin.ScreenHeader {...props} title="Lists" testID="ShowcaseScreenHeader" />;
}

export const ScreenHeaderItem = stateItem(
  { id: 'screen-header', group: 'navigation', title: 'ScreenHeader' },
  fill(
    states<Bar>(ScreenHeaderState, [
      { id: 'title' },
      { id: 'with-back', onBack: noop },
      { id: 'with-subtitle', onBack: noop, subtitle: '12 problems' },
      { id: 'drawer', onBack: noop, leading: 'drawer' },
      { id: 'with-actions', onBack: noop, actions: [SEARCH, ADD] },
    ]),
  ),
);

const SHARE: HeaderActionSpec = { icon: 'share', accessibilityLabel: 'Share', onPress: noop, testID: 'ShowcaseMenuScreenHeader-Share' };
const STAR: HeaderActionSpec = { icon: 'star', accessibilityLabel: 'Add to favourites', onPress: noop, testID: 'ShowcaseMenuScreenHeader-Star' };
const MORE: HeaderMenuSpec = {
  testID: 'ShowcaseMenuScreenHeader-More',
  accessibilityLabel: 'More',
  icon: 'ellipsis',
  items: [
    { label: 'Rename', icon: 'pencil', testID: 'ShowcaseMenuScreenHeader-Rename', onPress: noop },
    { label: 'Delete', icon: 'trash-2', destructive: true, testID: 'ShowcaseMenuScreenHeader-Delete', onPress: noop },
  ],
};

type MenuBar = Omit<ScreenHeaderSpec, 'title' | 'testID'>;

function MenuScreenHeaderState(props: MenuBar) {
  const skin = useSkin();
  return <skin.MenuScreenHeader {...props} title="Graph problems" testID="ShowcaseMenuScreenHeader" />;
}

export const MenuScreenHeaderItem = stateItem(
  { id: 'menu-screen-header', group: 'navigation', title: 'MenuScreenHeader' },
  fill(
    states<MenuBar>(MenuScreenHeaderState, [
      { id: 'title' },
      { id: 'with-back-and-menu', onBack: noop, menu: MORE },
      { id: 'with-actions-and-menu', onBack: noop, subtitle: '12 problems', actions: [SHARE], menu: MORE },
      { id: 'two-groups', onBack: noop, groups: [[SHARE], [STAR, MORE]] },
      { id: 'busy', onBack: noop, busy: true, menu: MORE },
      { id: 'with-status', leadingStatus: { label: 'Online', icon: 'cloud', testID: 'ShowcaseMenuScreenHeader-Status' }, menu: MORE },
    ]),
  ),
);

function Problems() {
  const skin = useSkin();
  return (
    <>
      {['Two Sum', 'Valid Anagram', 'Merge Intervals'].map((name) => (
        <skin.Card key={name}>
          <skin.Text variant="strong">{name}</skin.Text>
          <skin.Text variant="muted">Solved in 4 minutes</skin.Text>
        </skin.Card>
      ))}
    </>
  );
}

// `underHeader` moves the content only beneath a glass bar of the platform: on the web it is the same picture.
function ScreenScrollDefault() {
  const skin = useSkin();
  return (
    <View style={styles.screen}>
      <skin.ScreenScroll testID="ShowcaseScreenScroll">
        <Problems />
      </skin.ScreenScroll>
    </View>
  );
}

export const ScreenScrollItem = stateItem({ id: 'screen-scroll', group: 'navigation', title: 'ScreenScroll' }, fill([{ id: 'default', Component: ScreenScrollDefault }]));

function CollapsingHeaderExpanded() {
  const skin = useSkin();
  return (
    <View style={styles.screen}>
      <skin.CollapsingHeader
        testID="ShowcaseCollapsingHeader"
        scrollViewTestID="ShowcaseCollapsingHeader-Scroll"
        expanded={
          <skin.Stack gap="xs" padding="lg">
            <skin.Text variant="title">Favourites</skin.Text>
            <skin.Text variant="muted">12 problems</skin.Text>
          </skin.Stack>
        }
        compact={<skin.CompactHeader title="Favourites" onClose={noop} />}
      >
        <skin.Stack gap="sm" padding="md">
          <Problems />
        </skin.Stack>
      </skin.CollapsingHeader>
    </View>
  );
}

export const CollapsingHeaderItem = stateItem(
  { id: 'collapsing-header', group: 'navigation', title: 'CollapsingHeader' },
  fill([{ id: 'expanded', Component: CollapsingHeaderExpanded }]),
);

// The glass is the platform's own: on the web, and in a skin without it, the control shows with nothing behind its icon.
function GlassFillInControl() {
  const skin = useSkin();
  const colors = useSkinTheme().compact;
  return (
    <View testID="ShowcaseGlassFill" style={[styles.control, { borderColor: colors.line }]}>
      <skin.GlassFill interactive />
      <skin.Icon name="plus" size={22} />
    </View>
  );
}

export const GlassFillItem = stateItem({ id: 'glass-fill', group: 'navigation', title: 'GlassFill' }, [{ id: 'in-control', Component: GlassFillInControl }]);

const styles = StyleSheet.create({
  screen: { height: 360 },
  control: { width: 48, height: 48, borderRadius: 24, borderWidth: 1, alignItems: 'center', justifyContent: 'center', overflow: 'hidden' },
});
