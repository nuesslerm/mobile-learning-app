import { useState } from 'react';
import { Platform, Pressable, StyleSheet, View } from 'react-native';
import { Icon, PlacedText } from '@lib/skin/ui';

import { useReader } from '../state/useCases';
import { useJournal } from '../state/useJournal';
import { Capture, PairButton } from './Capture';
import { Glass } from './GlassMenu';
import { Sending } from './Status';
import { useScreen } from './useScreen';
import { Workspace } from './Workspace';

export function ReaderScreen() {
  const { chat } = useReader();
  const session = useJournal();
  const { right, bottom } = useScreen();
  const [capture, show] = useState<'new' | 'pair'>();
  if (session.answer) return <Workspace session={session} answer={session.answer} chat={chat} />;
  return (
    <View style={styles.screen} testID="LandscapeReader">
      {!capture && <Sending session={session} />}
      {capture ? (
        <Capture
          right={right}
          bottom={bottom + (Platform.OS === 'ios' ? 0 : 22)}
          session={session}
          close={() => {
            session.dismissMessage();
            show(undefined);
          }}
          reset={() => show(undefined)}
          chat={chat}
          mode="new"
          startPairing={capture === 'pair'}
        />
      ) : (
        <View style={[styles.actions, { bottom, right }]}>
          <PairButton paired={session.paired} open={() => show('pair')} />
          <Pressable
            testID="ReaderStart"
            accessibilityRole="button"
            accessibilityLabel="New problem"
            onPress={() => show('new')}
            style={styles.start}
          >
            {session.paired && <PlacedText style={styles.hint}>Tap + to start a new problem →</PlacedText>}
            <Glass>
              <View style={styles.button}>
                <Icon name="plus" color="#84e6d1" size={25} />
              </View>
            </Glass>
          </Pressable>
        </View>
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  screen: { flex: 1, flexDirection: 'row', backgroundColor: '#11151f' },
  actions: {
    position: 'absolute',
    flexDirection: 'row',
    alignItems: 'flex-end',
    gap: 8,
  },
  start: { flexDirection: 'row', alignItems: 'center' },
  hint: { lineHeight: 44, color: '#b4c3d7', fontSize: 16, fontWeight: '500', marginRight: 12 },
  button: {
    width: 44,
    height: 44,
    alignItems: 'center',
    justifyContent: 'center',
    borderRadius: 22,
  },
});
