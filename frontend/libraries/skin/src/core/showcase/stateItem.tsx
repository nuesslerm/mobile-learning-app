import type { ReactNode } from 'react';
import { StyleSheet, View } from 'react-native';

import { useSkin } from '../SkinContext';
import type { ShowcaseItem, ShowcaseState } from './catalog';

/** An item whose showcase row is its declared states, one under the other. */
export function stateItem(meta: Pick<ShowcaseItem, 'id' | 'group' | 'title'>, states: readonly ShowcaseState[]): ShowcaseItem {
  function StateList() {
    const skin = useSkin();
    return (
      <skin.Stack gap="md" testID={`ShowcaseStates-${meta.id}`}>
        {states.map((state) => (
          <skin.Stack key={state.id} gap="xs">
            <skin.Text variant="small">{state.id}</skin.Text>
            <StateBox state={state}>
              <state.Component />
            </StateBox>
          </skin.Stack>
        ))}
      </skin.Stack>
    );
  }
  return { ...meta, states, Component: StateList };
}

/** Gives a state the page's width when it fills, and its own width otherwise. */
export function StateBox({ state, testID, children }: { state: ShowcaseState; testID?: string; children: ReactNode }) {
  return (
    <View testID={testID} style={state.width === 'fill' ? styles.fill : styles.hug}>
      {children}
    </View>
  );
}

const styles = StyleSheet.create({
  hug: { alignSelf: 'flex-start' },
  fill: { alignSelf: 'stretch' },
});
