import { isTailnet } from '../domain/ports';
import { ModelDetails, ModelSetup } from './ModelSetup';
import { PasteField, type PasteProps } from './PasteField';
import { Dictation } from './Dictation';
import { useKeyboardFrame } from '@lib/keyboard';
import { Icon, PlacedInput, PlacedText } from '@lib/skin/ui';
import { useRef, useState } from 'react';
import { Image, Keyboard, Platform, Pressable, ScrollView, StyleSheet, type TextInput, View } from 'react-native';
import { Glass, GlassMenu } from './GlassMenu';
import { notation, sourcePreview, statement } from '../domain/presentation';
import type { PairMethod } from '../domain/ports';
import type { Evidence } from '../domain/journal';
import { useScreen } from './useScreen';
import { parseStream } from '../domain/problems';
import type { useJournal } from '../state/useJournal';

type Session = ReturnType<typeof useJournal>;
export function Item({ label, press, id }: { label: string; press: () => void; id?: string }) {
  return (
    <Pressable testID={id} accessibilityRole="button" onPress={press} style={styles.item}>
      <PlacedText style={styles.text}>{label}</PlacedText>
    </Pressable>
  );
}
function PasteAction({ id, label, paste }: PasteProps) {
  return <Item id={id} label={label} press={() => paste()} />;
}

type Mode = 'new' | 'fork' | 'continue';
type Source = 'photos' | 'camera' | 'clipboard';
const titles = { new: 'New problem', fork: 'New question', continue: 'Follow-up' } as const;

/** The example answer on screen, which follow-ups can be tried on before a device is paired. */
function demoFor(s: Session, mode: Mode) {
  return !s.paired && mode !== 'new' && s.answer?.code ? s.demo : undefined;
}

function hintFor(s: Session, mode: Mode, shortcut: boolean, waiting: boolean) {
  if (shortcut) return 'Take a screenshot with the desktop shortcut.';
  if (waiting) return 'Reading input…';
  if (mode === 'continue') return 'Use this answer and its sources.';
  if (mode === 'fork')
    return demoFor(s, mode)
      ? 'Try a follow-up on this code. The original stays in History.'
      : 'Branch from this answer. Keep the original.';
  if (s.answer) return 'Start fresh. This answer stays in History.';
  return s.paired ? 'Choose an input for this problem.' : 'Connect to send a problem.';
}

function OpenJobs({ session: s, close }: { session: Session; close: () => void }) {
  return (
    <>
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
      {s.canCancel &&
        s.jobs.map((job) => (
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
    </>
  );
}

function usePairing(s: Session, done: () => void) {
  const [address, setHost] = useState('');
  const host = s.defaultServer || address;
  const [credential, setCredential] = useState('');
  const [manual, setManual] = useState<PairMethod>();
  const [pending, setPending] = useState(false);
  const ready = !!host.trim() && !!credential.trim();

  async function connect() {
    if (!ready || pending) return;
    Keyboard.dismiss();
    setPending(true);
    const ok = await s.pair(host.trim(), credential.trim(), manual ?? 'code');
    setPending(false);
    setCredential('');
    if (!ok) return;
    done();
  }

  function enter(method: PairMethod) {
    setHost(address || s.server || '');
    setCredential('');
    setManual(method);
    s.dismissMessage();
  }


  function cancel() {
    if (pending) return;
    Keyboard.dismiss();
    setManual(undefined);
    setHost('');
    setCredential('');
    s.dismissMessage();
  }

  return { host, setHost, fixedHost: !!s.defaultServer, credential, setCredential, manual, ready, pending, connect, enter, cancel };
}

function ManualEntry({ form, compact }: { form: ReturnType<typeof usePairing>; compact: boolean }) {
  const { host, setHost, credential, setCredential, manual, ready, pending, connect, cancel } = form;
  const password = manual === 'password';
  const codeInput = useRef<React.ComponentRef<typeof TextInput>>(null);
  return (
    <View style={[styles.pair, compact && styles.entryRow]}>
      {!compact && (
        <PlacedText style={styles.hint}>
          {password ? 'Show your Reader password on your Mac' : 'Get a 5-minute code on your Mac'}{'\n'}
          <PlacedText style={styles.command}>{password ? 'wf secret get RCA_READER_PASSWORD' : 'wf rca pair --reader --show'}</PlacedText>
        </PlacedText>
      )}
      <View style={[styles.pair, compact && styles.entryFields]}>
        {form.fixedHost ? (
          <PlacedText style={styles.hint}>{host}</PlacedText>
        ) : (
          <PlacedInput
            testID="ReaderHostInput"
            accessibilityLabel="RCA server address"
            placeholder="https://reader.example.com"
            placeholderTextColor="#aab9cf"
            autoCapitalize="none"
            autoCorrect={false}
            keyboardType="url"
            returnKeyType="next"
            onSubmitEditing={() => codeInput.current?.focus()}
            value={host}
            editable={!pending}
            onChangeText={(address) => {
              setHost(address);
              setCredential('');
            }}
            style={styles.input}
          />
        )}
        <PlacedInput
          ref={codeInput}
          testID={password ? 'ReaderPasswordInput' : 'ReaderCodeInput'}
          accessibilityLabel={password ? 'Reader password' : 'Pairing code'}
          placeholder={password ? 'Reader password' : 'Pairing code'}
          textContentType={password ? 'password' : 'oneTimeCode'}
          placeholderTextColor="#aab9cf"
          autoCapitalize="none"
          autoCorrect={false}
          secureTextEntry
          returnKeyType="go"
          onSubmitEditing={() => void connect()}
          value={credential}
          editable={!pending}
          onChangeText={setCredential}
          style={styles.input}
        />
      </View>
      <View style={compact ? styles.pair : styles.entryActions}>
        <Item id="ReaderCancelEntry" label="Cancel" press={cancel} />
        <Pressable
          testID="ReaderConnect"
          accessibilityRole="button"
          disabled={!ready || pending}
          style={[styles.item, styles.retry, (!ready || pending) && styles.disabled]}
          onPress={() => void connect()}
        >
          <PlacedText style={styles.retryLabel}>{pending ? 'Connecting…' : 'Connect'}</PlacedText>
        </Pressable>
      </View>
    </View>
  );
}

type StatusProps = { session: Session; info: () => void };

function ConnectionStatus({ session: s, info }: StatusProps) {
  return (
    <View style={styles.pair}>
      {s.server && (
        <>
          <PlacedText style={styles.hint} testID="ReaderServer">
            {s.paired ? (s.online ? 'Connected' : 'Connecting…') : 'Disconnected'} · {s.server}
          </PlacedText>
          {s.paired ? (
            <Item id="ReaderDisconnect" label="Disconnect" press={s.disconnect} />
          ) : (
            <Item id="ReaderReconnect" label="Reconnect" press={s.reconnect} />
          )}
        </>
      )}
      {s.paired && s.online && (
        <ModelSetup data={s.deployment} open={info} />
      )}
    </View>
  );
}

function SavedStatus({ session: s, info }: StatusProps) {
  const privateServer = isTailnet(s.server || s.defaultServer);
  const status = s.online ? 'Connected' : s.connecting || s.paired ? 'Connecting…' : 'Disconnected';
  return (
    <View style={styles.pair}>
      <PlacedText style={styles.hint} testID="ReaderServer">
        {status} · {s.server || s.defaultServer}
      </PlacedText>
      {s.online ? (
        <ModelSetup data={s.deployment} open={info} />
      ) : (
        <PlacedText style={styles.hint}>{s.server && !s.paired ? 'Connection paused.' : privateServer ? 'Keep Tailscale on and RCA running on your Mac.' : 'Keep RCA running on your Mac.'}</PlacedText>
      )}
      {!s.connecting && <Item id="ReaderReconnect" label="Reconnect" press={s.reconnect} />}
      {s.paired && <Item id="ReaderDisconnect" label="Disconnect" press={s.disconnect} />}
    </View>
  );
}

function ConfiguredServer({ session: s, info, password }: StatusProps & { password: () => void }) {
  if (s.server || isTailnet(s.defaultServer) || s.connecting) {
    return <SavedStatus session={s} info={info} />;
  }
  return (
    <View style={styles.pair}>
      <PlacedText style={styles.hint}>{s.defaultServer}</PlacedText>
      <Item id="ReaderEnterPassword" label="Connect with Reader password" press={password} />
    </View>
  );
}

function PairForm({ session: s, compact, done, info }: StatusProps & { compact: boolean; done: () => void }) {
  const form = usePairing(s, done);
  const Paste = s.pasteButton ? PasteField : PasteAction;
  if (form.manual && !(s.defaultServer && s.server)) return <ManualEntry form={form} compact={compact} />;
  if (s.defaultServer) return <ConfiguredServer session={s} info={info} password={() => form.enter('password')} />;
  if (s.paired) return <ConnectionStatus session={s} info={info} />;
  const { host, setHost, credential, setCredential, ready, pending, connect, enter } = form;
  return (
    <View style={styles.pair}>
      {s.server && <ConnectionStatus session={s} info={info} />}
      {!credential && (
        <Pressable
          testID="ReaderEnterPassword"
          accessibilityRole="button"
          style={[styles.item, !s.server && styles.retry]}
          onPress={() => enter('password')}
        >
          <PlacedText style={s.server ? styles.text : styles.retryLabel}>Pair with password</PlacedText>
        </Pressable>
      )}
      <Paste
        id="ReaderAddress"
        label={host || 'Paste RCA invitation or address'}
        paste={(value) => {
          setCredential('');
          void s.paste('address', value).then((text) => {
            const [address, invite] = text.split('\n');
            setHost(address);
            setCredential(invite ?? '');
          });
        }}
      />
      {!!host && !credential && (
        <Paste
          id="ReaderInvite"
          label="Paste pairing code"
          paste={(value) => void s.paste('text', value).then(setCredential)}
        />
      )}
      {!credential && (
        <Item id="ReaderEnterCode" label="Enter one-time code" press={() => enter('code')} />
      )}
      {ready && <Item id="ReaderConnect" label={pending ? 'Connecting…' : 'Connect'} press={() => void connect()} />}
    </View>
  );
}

function PairedActions({
  session: s,
  mode,
  pseudo,
  chat,
  close,
  start,
  waiting,
  askForShortcut,
  capture,
}: {
  session: Session;
  mode: Mode;
  pseudo: boolean;
  chat?: (thread?: string) => void;
  close: () => void;
  start: () => void;
  waiting: boolean;
  askForShortcut: (yes: boolean) => void;
  capture: (source: Source) => Promise<void>;
}) {
  return (
    <>
      <Item id="ReaderScreenshot" label="Screenshot" press={() => askForShortcut(true)} />
      {(Platform.OS === 'ios' || Platform.OS === 'web') && s.dictate && (
        <Dictation
          disabled={waiting}
          notify={(message) => {
            askForShortcut(false);
            s.showMessage(message);
          }}
          submit={(uri) => {
            if (s.dictate?.(uri, mode, pseudo)) start();
          }}
        />
      )}
      <View style={styles.media}>
        <Item id="ReaderCamera" label="Camera" press={() => void capture('camera')} />
        <Item id="ReaderPick" label="Photo library" press={() => void capture('photos')} />
      </View>
      <Item id="ReaderPaste" label="Clipboard" press={() => void capture('clipboard')} />
      {mode === 'continue' && chat && !s.demo && s.answer?.code && (
        <Item
          id="ReaderChat"
          label="Discuss this answer in chat"
          press={() => {
            const thread = s.share();
            close();
            chat(thread);
          }}
        />
      )}
    </>
  );
}

function DemoActions({ session: s, mode, close }: { session: Session; mode: Mode; close: () => void }) {
  const demo = demoFor(s, mode);
  if (!demo) return null;
  const fork = mode === 'fork';
  const follow = (second: boolean) => {
    s.example(second, fork);
    close();
  };
  return (
    <>
      <Item id={fork ? 'ReaderBranch' : 'ReaderCount'} label={demo.prompts[0]} press={() => follow(false)} />
      <Item id="ReaderOne" label={demo.prompts[1]} press={() => follow(true)} />
    </>
  );
}

function pairLabel(s: Session, mode: Mode) {
  if (s.defaultServer) return 'RCA connection';
  if (s.paired) return 'Pair another RCA device';
  return demoFor(s, mode) ? 'Connect RCA to ask your own' : 'Connect to RCA';
}

function Header({ title, pairing, back }: { title: string; pairing: boolean; back: () => void }) {
  return (
    <View style={styles.header}>
      <PlacedText style={styles.title}>{title}</PlacedText>
      <Pressable
        testID="ReaderCaptureBack"
        accessibilityRole="button"
        accessibilityLabel={pairing ? 'Back' : 'Cancel'}
        onPress={back}
        style={styles.cancel}
      >
        <Icon name={pairing ? 'chevron-left' : 'x'} color="#eef3fa" size={18} />
      </Pressable>
    </View>
  );
}

function CaptureHeader({ session, mode, pairing, hint, back }: {
  session: Session;
  mode: Mode;
  pairing: boolean;
  hint: string;
  back: () => void;
}) {
  return (
    <>
      <Header title={pairing ? 'Connect to RCA' : titles[mode]} pairing={pairing} back={back} />
      {!pairing && <PlacedText style={styles.hint}>{hint}</PlacedText>}
      {!!session.message && <PlacedText style={styles.warning}>{session.message}</PlacedText>}
      {!pairing && mode === 'continue' && <OpenJobs session={session} close={back} />}
    </>
  );
}

function usePairKeyboard(pairing: boolean) {
  const keyboard = useKeyboardFrame();
  return Platform.OS === 'ios' && pairing && keyboard.visible ? keyboard.height : 0;
}

export function Capture({
  session: s,
  pseudo = false,
  startPairing = false,
  close,
  reset,
  chat,
  mode,
  right,
  bottom,
}: {
  right: number;
  bottom: number;
  session: Session;
  pseudo?: boolean;
  startPairing?: boolean;
  close: () => void;
  reset: () => void;
  chat?: (thread?: string) => void;
  mode: Mode;
}) {
  const [shortcut, setShortcut] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const [pairing, setPairing] = useState(startPairing);
  const [details, setDetails] = useState(false);
  const [height, setHeight] = useState(s.paired ? 264 : 166);
  const start = () => {
    if (mode === 'new') reset();
    close();
  };
  const native = Platform.OS === 'ios';
  const keyboardHeight = usePairKeyboard(pairing);
  const compact = keyboardHeight > 0;
  async function capture(source: Source) {
    if (waiting) return;
    setShortcut(false);
    setWaiting(true);
    try {
      if (await s.pick(mode, pseudo, source)) start();
    } finally {
      setWaiting(false);
    }
  }
  if (details && s.online && s.deployment) {
    return <ModelDetails data={s.deployment} close={() => setDetails(false)} />;
  }
  const hint = hintFor(s, mode, shortcut, waiting);
  const content = (
    <ScrollView
      onContentSizeChange={
        native
          ? undefined
          : (_, h) => {
              if (h > 0) setHeight(Math.ceil(h) + 2);
            }
      }
      testID="ReaderCapture"
      automaticallyAdjustsScrollIndicatorInsets={false}
      keyboardShouldPersistTaps="handled"
      style={native ? styles.nativeForm : styles.form}
      contentContainerStyle={styles.content}
    >
      {!compact && (
        <CaptureHeader session={s} mode={mode} pairing={pairing} hint={hint} back={() => {
          if (!pairing || startPairing) return close();
          s.dismissMessage();
          setPairing(false);
        }} />
      )}
      {pairing ? (
        <PairForm session={s} info={() => setDetails(true)} compact={compact} done={() => setPairing(false)} />
      ) : (
        <>
          {s.paired && (
            <PairedActions
              session={s}
              mode={mode}
              pseudo={pseudo}
              chat={chat}
              close={close}
              start={start}
              waiting={waiting}
              askForShortcut={setShortcut}
              capture={capture}
            />
          )}
          <DemoActions session={s} mode={mode} close={close} />
          {(!s.paired || mode === 'continue') && (
            <Item id="ReaderPair" label={pairLabel(s, mode)} press={() => setPairing(true)} />
          )}
          {mode === 'new' && (!s.paired || !s.answer) && (
            <Item
              id="ReaderDemo"
              label={'Try ' + s.nextDemo.title + ' demo'}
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
  if (!native)
    return (
      <GlassMenu height={height} bottom={bottom} right={right} close={close}>
        {content}
      </GlassMenu>
    );
  return (
    <View accessibilityViewIsModal style={StyleSheet.absoluteFill}>
      <Pressable
        testID="ReaderCloseHistory"
        accessibilityRole="button"
        accessibilityLabel="Dismiss menu"
        style={StyleSheet.absoluteFill}
        onPress={close}
      />
      <View
        pointerEvents="box-none"
        style={[
          styles.capture,
          { right, bottom },
          pairing && styles.pairMenu,
          compact && { bottom: keyboardHeight + 4, top: 4, width: '72%' },
        ]}
      >
        <Glass>{content}</Glass>
      </View>
    </View>
  );
}
export function Recovery({ session, close }: { session: Session; close: () => void }) {
  const job = session.failed[0];
  return (
    <View accessibilityViewIsModal style={styles.pane}>
      <ScrollView contentContainerStyle={styles.recovery}>
        <PlacedText style={styles.sourceLabel}>
          {job?.inputs.at(-1)?.text || session.answer?.question}
        </PlacedText>
        <PlacedText accessibilityRole="header" style={styles.failure}>
          {job ? 'Could not finish' : 'Answer updated'}
        </PlacedText>
        {!!job && (
          <PlacedText style={styles.sourceText}>
            Your question and sources are saved. Retry when you’re ready.
          </PlacedText>
        )}
        {!!session.message && <PlacedText style={styles.warning}>{session.message}</PlacedText>}
      </ScrollView>
      <View style={styles.choices}>
        <Pressable testID="ReaderKeep" accessibilityRole="button" onPress={close} style={styles.choice}>
          <PlacedText style={styles.sourceText}>Keep reading</PlacedText>
        </Pressable>
        {!!job && (
          <Pressable
            testID="ReaderRetry"
            accessibilityRole="button"
            onPress={() => {
              void session.retry(job);
              close();
            }}
            style={[styles.choice, styles.retry]}
          >
            <PlacedText style={styles.retryLabel}>Retry</PlacedText>
          </Pressable>
        )}
      </View>
    </View>
  );
}

function CaptureText({ source }: { source: Evidence }) {
  const [expanded, setExpanded] = useState(false);
  const ax = source.desktop?.ax;
  if (!ax) return <PlacedText style={styles.sourceText}>{source.text}</PlacedText>;
  const preview = sourcePreview(ax.blocks);
  return (
    <>
      {!expanded && !!preview && (
        <PlacedText numberOfLines={3} style={styles.sourceText}>{preview}</PlacedText>
      )}
      <Pressable
        testID={'ReaderOriginal-' + source.id}
        accessibilityRole="button"
        accessibilityState={{ expanded }}
        onPress={() => setExpanded(!expanded)}
        style={styles.original}
      >
        <PlacedText style={styles.sourceLabel}>{expanded ? 'Hide original text' : 'Show original text'}</PlacedText>
        <Icon name={expanded ? 'chevron-up' : 'chevron-down'} color="#dce8f8" size={16} />
      </Pressable>
      {expanded && (
        <PlacedText style={styles.sourceText}>{ax.blocks.map((block) => block.text).join('\n')}</PlacedText>
      )}
    </>
  );
}

export function Sources({ session, add }: { session: Session; add: () => void }) {
  const [selected, setSelected] = useState('');
  const [showProblem, setShowProblem] = useState(false);
  const { right } = useScreen();
  const history = session.answer?.revisions?.slice(0, -1).reverse() ?? [];
  const previous = history.find((r) => r.id === selected);
  const problem = previous ? parseStream(previous.text).question : session.answer?.question;
  const sources = previous?.sources ?? session.answer?.sources ?? [];
  const captures = sources.filter((s) => s.kind === 'image' || s.kind === 'ax').length;
  const labels = { ax: 'Accessibility text', image: 'Image', chat: 'RCA chat', speech: 'Dictation', example: 'Follow-up' };
  return (
    <ScrollView
      testID="ReaderSourceList"
      style={styles.pane}
      contentContainerStyle={[styles.sources, { paddingRight: right + 10 }]}
    >
      <View style={styles.sourceHeader}>
        <PlacedText accessibilityRole="header" style={styles.sourceHeading}>
          Sources{captures > 0 ? ` · ${captures} ${captures === 1 ? 'capture' : 'captures'}` : ''}
        </PlacedText>
        <Pressable testID="ReaderContinue" accessibilityRole="button" onPress={add} style={styles.add}>
          <PlacedText style={styles.sourceLabel}>Add context</PlacedText>
        </Pressable>
      </View>
      {!!problem && (
        <View style={styles.sourceCard}>
          <Pressable
            testID="ReaderFullProblem"
            accessibilityRole="button"
            accessibilityState={{ expanded: showProblem }}
            onPress={() => setShowProblem(!showProblem)}
            style={styles.sourceHeader}
          >
            <PlacedText style={styles.sourceLabel}>Full problem</PlacedText>
            <Icon name={showProblem ? 'chevron-up' : 'chevron-down'} color="#dce8f8" size={16} />
          </Pressable>
          {showProblem && <PlacedText style={styles.sourceText}>{notation(statement(problem))}</PlacedText>}
        </View>
      )}
      {!previous && !!session.answer?.attempt && (
        <View>
          <PlacedText style={styles.warning}>Captured attempt</PlacedText>
          <PlacedText style={styles.text}>{session.answer.attempt}</PlacedText>
        </View>
      )}
      {history.map((version, i) => (
        <Item
          key={version.id}
          label={
            selected === version.id ? 'Return to latest answer' : 'Earlier answer ' + (history.length - i)
          }
          press={() => setSelected(selected === version.id ? '' : version.id)}
        />
      ))}
      {previous && <PlacedText style={styles.text}>{previous.text}</PlacedText>}
      {sources.slice().reverse().map((s) => (
        <View key={s.id} style={styles.sourceCard}>
          <PlacedText style={styles.sourceLabel}>
            {s.kind === 'example' && s.id === sources[0]?.id
              ? session.demo?.title ?? session.answer?.problemTitle ?? 'Problem'
              : s.desktop?.ax && s.kind === 'image'
                ? 'Image and accessibility text'
                : labels[s.kind]}
            {s.desktop?.requested === 'hybrid' && !(s.desktop.ax && s.kind === 'image')
              ? ' · Partial capture'
              : ''}
          </PlacedText>
          <CaptureText source={s} />
          {s.kind === 'image' && s.uri && (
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
  recovery: { paddingHorizontal: 18, paddingVertical: 26, gap: 18 },
  failure: { marginTop: 16, color: '#ffa98c', fontSize: 17, fontWeight: '600' },
  choices: { flexDirection: 'row', gap: 10, paddingHorizontal: 18, paddingTop: 8, paddingBottom: 26 },
  choice: { flex: 1, minHeight: 46, borderRadius: 16, alignItems: 'center', justifyContent: 'center', backgroundColor: '#283749' },
  retry: { backgroundColor: '#84e6d1' },
  retryLabel: { color: '#102129', fontWeight: '600', fontSize: 15 },
  original: { flexDirection: 'row', alignItems: 'center', justifyContent: 'flex-end', gap: 8, minHeight: 44 },
  sources: { paddingLeft: 10, paddingBottom: 86, gap: 9 },
  sourceHeader: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', paddingLeft: 6 },
  sourceHeading: { color: '#edf3fe', fontSize: 16, fontWeight: '600' },
  add: { minHeight: 44, paddingHorizontal: 10, justifyContent: 'center' },
  sourceCard: { borderRadius: 13, paddingHorizontal: 14, paddingVertical: 11, backgroundColor: '#202c3e', gap: 6 },
  sourceLabel: { fontSize: 14, color: '#84e6d1', fontWeight: '600' },
  sourceText: { color: '#eef3fa', fontSize: 15, lineHeight: 19 },
  form: { flex: 1 },
  capture: {
    position: 'absolute',
    top: 8,
    width: 298,
    justifyContent: 'flex-end',
  },
  nativeForm: { flexGrow: 0, flexShrink: 1 },
  media: { flexDirection: 'row', gap: 14 },
  pairMenu: { width: 400, maxWidth: '80%' },
  command: { fontFamily: Platform.OS === 'ios' ? 'Menlo' : 'monospace', color: '#eef3fa' },
  entryRow: { flexDirection: 'row', gap: 8 },
  entryFields: { flex: 1 },
  entryActions: { flexDirection: 'row', justifyContent: 'flex-end', gap: 8 },
  input: {
    minHeight: 44,
    paddingHorizontal: 12,
    backgroundColor: '#101826cc',
    borderRadius: 12,
    color: '#eef3fa',
    fontSize: 16,
  },
  disabled: { opacity: 0.45 },
  pair: { gap: 4 },
  header: {
    flexDirection: 'row',
    alignItems: 'center',
    marginTop: -7,
    marginBottom: -8,
  },
  title: {
    flex: 1,
    color: '#84e6d1',
    fontSize: 16,
    fontWeight: '600',
    paddingLeft: 7,
  },
  cancel: {
    width: 44,
    height: 44,
    alignItems: 'center',
    justifyContent: 'center',
  },
  hint: {
    color: '#c4d1e4',
    fontSize: 14,
    lineHeight: 18,
    marginHorizontal: 7,
    marginBottom: 6,
  },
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
