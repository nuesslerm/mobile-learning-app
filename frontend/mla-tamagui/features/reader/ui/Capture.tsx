import { PlacedText, TextField } from '@lib/skin/ui';
import { useState } from 'react';
import { Image, Pressable, ScrollView, StyleSheet, View } from 'react-native';
import type { useJournal } from '../state/useJournal';

type Session = ReturnType<typeof useJournal>;
export function Item({ label, press, id }: { label: string; press: () => void; id?: string }) {
  return (
    <Pressable testID={id} accessibilityRole="button" onPress={press} style={styles.item}>
      <PlacedText style={styles.text}>{label}</PlacedText>
    </Pressable>
  );
}
export function Capture({
  session: s,
  close,
  reset,
  chat,
}: {
  session: Session;
  close: () => void;
  reset: () => void;
  chat?: () => void;
}) {
  const [host, setHost] = useState('');
  const [code, setCode] = useState('');
  const [question, setQuestion] = useState('');
  const [mode, setMode] = useState<'new' | 'fork' | 'continue'>(s.answer ? 'continue' : 'new');
  const [pairing, setPairing] = useState(false);
  const start = () => {
    if (mode === 'new') reset();
    close();
  };
  return (
    <ScrollView
      testID="ReaderCapture"
      keyboardShouldPersistTaps="handled"
      automaticallyAdjustKeyboardInsets
      style={styles.pane}
      contentContainerStyle={styles.content}
    >
      {!!s.message && <PlacedText style={styles.warning}>{s.message}</PlacedText>}
      {s.failed.map((job) => (
        <Item
          id="ReaderRetry"
          key={job.id}
          label={'Retry · ' + job.inputs[0].text}
          press={() => {
            void s.retry(job);
            close();
          }}
        />
      ))}
      {s.jobs.map((job) => (
        <Item
          key={job.id}
          id={'ReaderCancel-' + job.id}
          label={'Cancel · ' + job.inputs[0].text}
          press={() => {
            s.cancel(job.id);
            close();
          }}
        />
      ))}
      {pairing ? (
        <View>
          <TextField
            testID="ReaderAddress"
            keyboard="url"
            value={host}
            onChangeText={setHost}
            placeholder="RCA address"
          />
          <TextField
            testID="ReaderInvite"
            value={code}
            onChangeText={setCode}
            secure
            placeholder="One-time pairing code"
          />
          <Item
            label="Connect"
            press={() => {
              void s.pair(host, code).then((ok) => {
                if (ok) {
                  setMode('new');
                  setPairing(false);
                }
              });
            }}
          />
        </View>
      ) : (
        <>
          {s.paired && (
            <>
              {s.answer && (
                <View style={styles.modes}>
                  {(['continue', 'fork', 'new'] as const).map((m, i) => (
                    <Pressable
                      testID={'ReaderMode-' + m}
                      key={m}
                      accessibilityRole="button"
                      accessibilityState={{ selected: m === mode }}
                      style={[styles.item, m === mode && styles.chosen]}
                      onPress={() => setMode(m)}
                    >
                      <PlacedText style={styles.text}>
                        {['Add context', 'New question', 'New problem'][i]}
                      </PlacedText>
                    </Pressable>
                  ))}
                </View>
              )}
              <Item
                id="ReaderPick"
                label="Choose screenshots"
                press={() => {
                  void s.pick(mode).then((ok) => {
                    if (ok) start();
                  });
                }}
              />
              <TextField
                testID="ReaderQuestion"
                value={question}
                onChangeText={setQuestion}
                placeholder="Type or dictate a question"
              />
              <Item
                label="Send to RCA"
                press={() => {
                  if (question.trim()) {
                    s.text(question, mode);
                    start();
                  }
                }}
              />
              {chat && s.answer?.code && (
                <Item
                  label="Discuss this answer in chat"
                  press={() => {
                    s.share();
                    close();
                    chat();
                  }}
                />
              )}
            </>
          )}
          {s.answer?.sources[0]?.kind === 'example' && s.answer.code && (
            <>
              <Item
                id="ReaderCount"
                label="How many shortest chains are there?"
                press={() => {
                  s.example(false, false);
                  close();
                }}
              />
              <Item
                id="ReaderOne"
                label="Show one example"
                press={() => {
                  s.example(true, false);
                  close();
                }}
              />
              <Item
                id="ReaderBranch"
                label="New question · branch from here"
                press={() => {
                  s.example(false, true);
                  close();
                }}
              />
            </>
          )}
          <Item
            id="ReaderPair"
            label={s.paired ? 'Pair another RCA device' : 'Pair with RCA'}
            press={() => setPairing(true)}
          />
          <Item
            id="ReaderDemo"
            label="New problem · Word Ladder II demo"
            press={() => {
              reset();
              s.sample();
              close();
            }}
          />
        </>
      )}
    </ScrollView>
  );
}
export function Sources({ session }: { session: Session }) {
  return (
    <ScrollView style={styles.pane} contentContainerStyle={styles.content}>
      {!!session.answer?.attempt && (
        <View>
          <PlacedText style={styles.warning}>Captured attempt</PlacedText>
          <PlacedText style={styles.text}>{session.answer.attempt}</PlacedText>
        </View>
      )}
      {session.answer?.sources.map((s) => (
        <View key={s.id}>
          <PlacedText style={styles.text}>{s.text}</PlacedText>
          {s.uri && (
            <ScrollView maximumZoomScale={5} minimumZoomScale={1}>
              <Image
                source={{ uri: s.uri }}
                style={styles.image}
                resizeMode="contain"
                accessibilityLabel={s.text}
              />
            </ScrollView>
          )}
        </View>
      ))}
    </ScrollView>
  );
}
const styles = StyleSheet.create({
  pane: { width: '50%', position: 'absolute', right: 0, top: 0, bottom: 0, backgroundColor: '#101826fa' },
  content: { padding: 12, paddingBottom: 92, gap: 6 },
  item: {
    borderRadius: 13,
    minHeight: 44,
    backgroundColor: '#243245',
    justifyContent: 'center',
    paddingHorizontal: 12,
    paddingVertical: 7,
  },
  text: { color: '#eef3fa', fontSize: 14 },
  warning: { color: '#ffd390' },
  field: {
    color: '#fff',
    backgroundColor: '#192234',
    minHeight: 46,
    borderRadius: 12,
    padding: 11,
    marginVertical: 5,
    fontSize: 15,
  },
  chosen: { backgroundColor: '#26645f' },
  modes: { flexDirection: 'row', flexWrap: 'wrap', gap: 4 },
  image: { height: 280, width: '100%' },
});
