import { useLifetime } from '@lib/effects';
import { Logger } from '@lib/logging';
import { useRef, useState } from 'react';
import { useReader } from '../state/useCases';
import { ContentDialog, Icon, PlacedText, Text } from '@lib/skin/ui';
import { Pressable, StyleSheet, View, useWindowDimensions } from 'react-native';
import type { Deployment } from '../domain/ports';

function modelName(id: string) {
  const match = /^claude-(opus|sonnet|haiku)-(\d+)-(\d+)$/.exec(id);
  if (!match) return id;
  const [, family, major, minor] = match;
  return 'Claude ' + family[0].toUpperCase() + family.slice(1) + ' ' + major + '.' + minor;
}

type Field = { id: string; label: string; value: string };

function fields(data: Deployment): Field[] {
  const { version, model, effort, provider, deadlineSeconds, fallback } = data;
  const rows = [{ id: 'Build', label: 'RCA build', value: version }];
  if (model) rows.push({ id: 'Model', label: 'Model ID', value: model });
  if (effort) rows.push({ id: 'Effort', label: 'Reasoning effort', value: effort });
  if (provider) rows.push({ id: 'Provider', label: 'Provider', value: provider });
  if (deadlineSeconds !== undefined) rows.push({ id: 'Limit', label: 'Time limit', value: deadlineSeconds + ' seconds' });
  if (fallback !== undefined) rows.push({ id: 'Backup', label: 'Backup model', value: fallback ?? 'None' });
  return rows;
}

export function ModelDetails({ data, close }: { data: Deployment; close: () => void }) {
  const { height } = useWindowDimensions();
  const contentHeight = Math.max(100, height - 164);
  const rows = fields(data);
  const rowHeight = Math.max(34, Math.min(44, Math.floor((contentHeight - 26) / rows.length)));
  const { run } = useReader();
  const latest = useRef(0);
  const reset = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useLifetime(() => () => {
    latest.current++;
    clearTimeout(reset.current);
  });
  const [feedback, setFeedback] = useState<{ id: string; ok: boolean }>();
  async function copy({ id, value }: Field) {
    const attempt = ++latest.current;
    clearTimeout(reset.current);
    setFeedback(undefined);
    let ok = false;
    try {
      ok = await run({ kind: 'CopyText', text: value });
    } catch (error) {
      Logger.withError(error).warn('reader.copy_failed');
    }
    if (attempt !== latest.current) return;
    setFeedback({ id, ok });
    reset.current = setTimeout(() => setFeedback(undefined), 2500);
  }
  return (
    <ContentDialog
      open
      title="Reader model setup"
      testID="ReaderModelSetup"
      onOpenChange={(open) => { if (!open) close(); }}
      maxContentHeight={contentHeight}
      closeLabel="Done"
    >
      {rows.map((field) => {
        const result = feedback?.id === field.id ? feedback : undefined;
        return (
          <Pressable
            key={field.id}
            testID={'ReaderCopy' + field.id}
            accessibilityRole="button"
            accessibilityLabel={'Copy ' + field.label + ', ' + field.value}
            accessibilityValue={result && { text: result.ok ? 'Copied' : 'Copy failed' }}
            accessibilityLiveRegion="polite"
            onPress={() => void copy(field)}
            style={({ pressed }) => [styles.row, { minHeight: rowHeight }, pressed && styles.pressed]}
          >
            <Text variant="small" tone="muted">{field.label}</Text>
            <View style={styles.value}>
              <Text variant="small">{field.value}</Text>
            </View>
            {result ? (
              <Text variant="small" tone={result.ok ? 'default' : 'danger'} testID="ReaderCopyStatus">
                {result.ok ? 'Copied' : 'Copy failed'}
              </Text>
            ) : <Icon name="copy" tone="muted" size={16} />}
          </Pressable>
        );
      })}
      {data.answerMode === 'combined' && (
        <Text variant="small" tone="muted">Code and explanation stream in one response.</Text>
      )}
    </ContentDialog>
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
  row: { flexDirection: 'row', alignItems: 'center', gap: 10 },
  pressed: { opacity: 0.6 },
  label: { color: '#c4cedc', fontSize: 14 },
  value: { flex: 1, alignItems: 'flex-end' },
});
