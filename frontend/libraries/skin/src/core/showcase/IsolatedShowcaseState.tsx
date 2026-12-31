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

/** Web: every animation is over at once, so a state that spins is the same picture on every read and one that fades in is in. */
const STILL = '[data-testid="ShowcaseIsolated"] *{animation-duration:0s!important;animation-delay:0s!important;animation-iteration-count:1!important}';

/** Isolated mode: one showcase state alone on a bare page at its natural size, the reference a Figma component is compared with. */
export function IsolatedShowcaseState({ itemId, stateId, skinName, SkinWrap }: IsolatedShowcaseStateProps) {
  const state = SHOWCASE_ITEMS.find((item) => item.id === itemId)?.states?.find((entry) => entry.id === stateId);
  return (
    <View style={styles.page} testID="ShowcaseIsolated">
      {Platform.OS === 'web' ? createElement('style', null, STILL) : null}
      <View pointerEvents="none" style={StyleSheet.absoluteFill}>
        <SkinWrap name={skinName}>
          <Backdrop />
        </SkinWrap>
      </View>
      <View style={styles.inset}>
        <SkinWrap name={skinName}>
          {state ? (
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
