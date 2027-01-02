import { useState } from 'react';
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

/** An item whose states draw on the whole screen: its showcase row is a button a state, which opens that state in the row's own screen. */
export function pageItem(meta: Pick<ShowcaseItem, 'id' | 'group' | 'title'>, states: readonly ShowcaseState[]): ShowcaseItem {
  function StateButtons() {
    const skin = useSkin();
    const [shown, setShown] = useState<{ state: ShowcaseState; turn: number } | null>(null);
    return (
      <skin.Stack gap="sm" padding="lg" grow testID={`ShowcaseStates-${meta.id}`}>
        {states.map((state) => (
          <skin.Button
            key={state.id}
            emphasis="outline"
            label={state.id}
            testID={`ShowcaseOpen-${meta.id}-${state.id}`}
            onPress={() => setShown({ state, turn: (shown?.turn ?? 0) + 1 })}
          />
        ))}
        {shown ? <shown.state.Component key={shown.turn} /> : null}
      </skin.Stack>
    );
  }
  return { ...meta, frame: 'screen', specimen: 'page', states, Component: StateButtons };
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
