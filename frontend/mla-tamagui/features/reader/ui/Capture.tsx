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
  mode,
}: {
  session: Session;
  close: () => void;
  reset: () => void;
  chat?: () => void;
  mode: 'new' | 'fork' | 'continue';
}) {
  const [host, setHost] = useState('');
  const [code, setCode] = useState('');
  const [question, setQuestion] = useState('');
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
      style={styles.form}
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
                  if (s.answer) close();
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
              {mode === 'continue' && chat && s.answer?.code && (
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
          {mode !== 'new' && s.answer?.sources[0]?.kind === 'example' && s.answer.code && (
            <>
              {mode === 'continue' ? (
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
                </>
              ) : (
                <Item
                  id="ReaderBranch"
                  label="Ask how many shortest chains exist"
                  press={() => {
                    s.example(false, true);
                    close();
                  }}
                />
              )}
            </>
          )}
          <Item
            id="ReaderPair"
            label={s.paired ? 'Pair another RCA device' : 'Pair with RCA'}
            press={() => setPairing(true)}
          />
          {mode === 'new' && (
            <Item
              id="ReaderDemo"
              label="Try Word Ladder II demo"
              press={() => {
                reset();
                s.sample();
                close();
              }}
            />
          )}
        </>
      )}
    </ScrollView>
  );
}
export function Sources({ session, add }: { session: Session; add: () => void }) {
  return (
    <ScrollView style={styles.pane} contentContainerStyle={[styles.content, { paddingBottom: 86 }]}>
      <Item id="ReaderContinue" label="Add context" press={add} />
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
  pane: {
    width: '50%',
    position: 'absolute',
    right: 0,
    top: 0,
    bottom: 0,
    backgroundColor: '#101826fa',
  },
  form: { flex: 1 },
  content: { padding: 10, gap: 4 },
  item: {
    borderRadius: 13,
    minHeight: 44,
    backgroundColor: '#ffffff0d',
    justifyContent: 'center',
    paddingHorizontal: 12,
    paddingVertical: 7,
  },
  text: { color: '#eef3fa', fontSize: 14 },
  warning: { color: '#ffd390' },
  image: { height: 280, width: '100%' },
});
