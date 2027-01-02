import { Icon, PlacedText } from '@lib/skin/ui';
import { Pressable, ScrollView, StyleSheet, View } from 'react-native';
import type { Deployment } from '../domain/ports';
import { useScreen } from './useScreen';

function modelName(id: string) {
  const match = /^claude-(opus|sonnet|haiku)-(\d+)-(\d+)$/.exec(id);
  if (!match) return id;
  const [, family, major, minor] = match;
  return 'Claude ' + family[0].toUpperCase() + family.slice(1) + ' ' + major + '.' + minor;
}

function Row({ label, value }: { label: string; value: string }) {
  return (
    <View style={styles.row}>
      <PlacedText style={styles.label}>{label}</PlacedText>
      <PlacedText style={styles.value}>{value}</PlacedText>
    </View>
  );
}

export function ModelDetails({ data, close }: { data: Deployment; close: () => void }) {
  const screen = useScreen();
  const { version, model, effort, provider, deadlineSeconds, fallback, answerMode } = data;
  return (
    <View accessibilityViewIsModal onAccessibilityEscape={close} style={[styles.shade, { paddingRight: screen.right, paddingBottom: screen.bottom }]}>
      <Pressable accessibilityLabel="Dismiss model setup" style={StyleSheet.absoluteFill} onPress={close} />
      <View testID="ReaderModelSetup" accessibilityViewIsModal style={styles.dialog}>
        <ScrollView contentContainerStyle={styles.body}>
          <PlacedText accessibilityRole="header" style={styles.title}>Reader model setup</PlacedText>
          {model && <Row label="Model ID" value={model} />}
          {effort && <Row label="Reasoning effort" value={effort} />}
          {provider && <Row label="Provider" value={provider} />}
          {deadlineSeconds !== undefined && <Row label="Time limit" value={deadlineSeconds + ' seconds'} />}
          {fallback !== undefined && <Row label="Backup model" value={fallback ?? 'None'} />}
          <Row label="RCA build" value={version} />
          {answerMode === 'combined' && (
            <PlacedText style={styles.note}>RCA streams code and explanation in one response.</PlacedText>
          )}
        </ScrollView>
        <Pressable testID="ReaderCloseModelSetup" accessibilityRole="button" onPress={close} style={styles.done}>
          <PlacedText style={styles.title}>Done</PlacedText>
        </Pressable>
      </View>
    </View>
  );
}

export function ModelSetup({ data, open }: { data?: Deployment; open: () => void }) {
  if (!data) return <PlacedText testID="ReaderVersion" style={styles.label}>RCA version unavailable</PlacedText>;
  const summary = ['RCA ' + data.version, data.model && modelName(data.model), data.effort].filter(Boolean).join(' · ');
  return (
    <View style={styles.summary}>
      <PlacedText testID="ReaderVersion" style={[styles.label, styles.summaryText]}>{summary}</PlacedText>
      <Pressable
        testID="ReaderModelInfo"
        accessibilityRole="button"
        accessibilityLabel="Show Reader model setup"
        onPress={open}
        style={styles.info}
      >
        <Icon name="info" size={21} color="#84e6d1" />
      </Pressable>
    </View>
  );
}

const styles = StyleSheet.create({
  summary: { flexDirection: 'row', alignItems: 'center' },
  summaryText: { flex: 1 },
  info: { width: 44, height: 44, justifyContent: 'center', alignItems: 'center' },
  shade: { ...StyleSheet.absoluteFill, justifyContent: 'flex-end', alignItems: 'flex-end', padding: 10, backgroundColor: '#03081088' },
  dialog: { width: 400, maxWidth: '100%', maxHeight: '100%', borderRadius: 22, backgroundColor: '#1e2939', overflow: 'hidden' },
  body: { paddingTop: 16, paddingHorizontal: 18, gap: 4 },
  title: { color: '#84e6d1', fontWeight: '600', fontSize: 16 },
  row: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 14, minHeight: 28 },
  label: { color: '#c4cedc', fontSize: 14 },
  value: { color: '#f1f5fc', fontSize: 14, fontWeight: '500', textAlign: 'right', flexShrink: 1 },
  note: { color: '#dce6f4', fontSize: 14, lineHeight: 19, paddingTop: 10, borderTopWidth: StyleSheet.hairlineWidth, borderTopColor: '#485368' },
  done: { alignSelf: 'flex-end', minHeight: 46, justifyContent: 'center', paddingHorizontal: 18 },
});
