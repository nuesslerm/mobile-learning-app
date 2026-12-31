import { createElement } from 'react';
import type { ComponentType, ReactNode } from 'react';
import { Platform, StyleSheet, View } from 'react-native';

import { useSkin } from '../SkinContext';
import type { SkinId } from '../skinSelection';
import { SHOWCASE_ITEMS } from './items';
import { StateBox } from './stateItem';

export interface IsolatedShowcaseStateProps {
  itemId: string | undefined;
  stateId: string | undefined;
  skinName: SkinId;
  SkinWrap: ComponentType<{ name: SkinId; children: ReactNode }>;
}

/**
 * Web: every animation is over at once, so a state that spins is the same picture on every read and one that fades in is in.
 * No caret, focus ring, scroll bar or resize grip either: the first blinks, and all four are the browser's own, not the skin's.
 */
const STILL =
  '*{animation-duration:0s!important;animation-delay:0s!important;animation-iteration-count:1!important;caret-color:transparent!important;scrollbar-width:none!important;resize:none!important}*:focus{outline:none!important}';

/** Isolated mode: one showcase state alone on a bare page at its natural size (the whole page for one that draws on it), the reference a Figma component is compared with. */
export function IsolatedShowcaseState({ itemId, stateId, skinName, SkinWrap }: IsolatedShowcaseStateProps) {
  const item = SHOWCASE_ITEMS.find((entry) => entry.id === itemId);
  const state = item?.states?.find((entry) => entry.id === stateId);
  const page = state !== undefined && item?.specimen === 'page';
  return (
    <View style={styles.page} testID="ShowcaseIsolated">
      {Platform.OS === 'web' ? createElement('style', null, STILL) : null}
      <View pointerEvents="none" style={StyleSheet.absoluteFill}>
        <SkinWrap name={skinName}>
          <Backdrop />
        </SkinWrap>
      </View>
      <View style={page ? styles.page : styles.inset}>
        <SkinWrap name={skinName}>
          {page ? (
            <View style={styles.page} testID="ShowcaseSpecimen">
              <state.Component />
            </View>
          ) : state ? (
            <StateBox state={state} testID="ShowcaseSpecimen">
              <state.Component />
            </StateBox>
          ) : (
            <Missing itemId={itemId} stateId={stateId} />
          )}
        </SkinWrap>
      </View>
    </View>
  );
}

function Backdrop() {
  const skin = useSkin();
  return <skin.Stack grow surface="base" />;
}

function Missing({ itemId, stateId }: { itemId: string | undefined; stateId: string | undefined }) {
  const skin = useSkin();
  return <skin.Text testID="ShowcaseStateMissing">{`No showcase state "${stateId}" on item "${itemId}"`}</skin.Text>;
}

const styles = StyleSheet.create({
  page: { flex: 1 },
  inset: { padding: 24 },
});
