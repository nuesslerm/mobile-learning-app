import { useSkinTheme } from '@lib/skin';
import { Row, Stack } from '@lib/skin/layout';
import { Button, PlacedText, Text } from '@lib/skin/ui';
import { View } from 'react-native';

import { jsonText } from '../../domain/console/caseFields';
import type { CaseFocus, ConsoleResult, LastInput } from '../../domain/console/consoleResult';
import { ValueCard } from './ValueCard';

type Tone = 'success' | 'destructive' | undefined;

export type ResultActions = {
  marked: boolean;
  onShowLine: () => void;
  canOpenCase: (label: string) => boolean;
  onOpenCase: (label: string) => void;
};

const HEADLINES = { 'wrong-answer': 'Wrong Answer', 'runtime-error': 'Runtime Error', 'time-limit': 'Time Limit Exceeded', 'compile-error': 'Compile Error', accepted: 'Accepted', custom: 'Custom case', 'run-failed': 'Run failed' } as const;

const runtimeText = (ms: number) => `Runtime ${Math.round(ms)} ms`;

function Headline({ text, tone }: { text: string; tone: Tone }) {
  const { colors } = useSkinTheme();
  return (
    <PlacedText role="status" aria-live="polite" testID="ConsoleResultVerdict" style={{ fontSize: 18, lineHeight: 28, color: tone === 'success' ? colors.statusGreen : tone === 'destructive' ? colors.statusRed : colors.textPrimary, fontWeight: '600' }}>
      {text}
    </PlacedText>
  );
}

function Counts({ result }: { result: Extract<ConsoleResult, { counts: unknown }> }) {
  return result.counts ? (
    <Text variant="muted" testID="ConsoleResultCounts">
      {`${result.counts.correct} / ${result.counts.total} testcases passed`}
    </Text>
  ) : null;
}

function Inputs({ inputs, id }: { inputs: Record<string, unknown>; id: string }) {
  return (
    <>
      {Object.entries(inputs).map(([name, value]) => (
        <ValueCard key={name} id={`${id}-${name}`} caption={name} value={jsonText(value)} />
      ))}
    </>
  );
}

function Stdout({ text }: { text: string }) {
  return text ? <ValueCard id="ConsoleResultStdout" caption="Stdout" value={text} /> : null;
}

function Focus({ focus, wrong }: { focus: CaseFocus; wrong: boolean }) {
  return (
    <Stack gap="md" testID="ConsoleResultFocus">
      <Inputs inputs={focus.inputs} id="ConsoleResultInput" />
      <ValueCard id="ConsoleResultOutput" caption="Output" value={jsonText(focus.actual)} tone={wrong ? 'red10' : undefined} />
      <ValueCard id="ConsoleResultExpected" caption="Expected" value={jsonText(focus.expected)} />
      <Stdout text={focus.stdout} />
    </Stack>
  );
}

function LastExecuted({ input, actions }: { input: LastInput; actions: ResultActions }) {
  return (
    <Stack gap="sm" testID="ConsoleResultLastInput">
      <Row align="center" distribute="between">
        <Text variant="muted">Last Executed Input</Text>
        {actions.canOpenCase(input.label) ? (
          <Button label="Open Testcase" emphasis="plain" testID="ConsoleResultOpenCase" icon="file-text" onPress={() => actions.onOpenCase(input.label)} />
        ) : null}
      </Row>
      {Object.entries(input.inputs).map(([name, value]) => (
        <ValueCard key={name} id={`ConsoleResultLast-${name}`} caption={`${name} =`} value={jsonText(value)} />
      ))}
    </Stack>
  );
}

function ErrorBox({ message, line, fileName, actions }: { message: string; line: number | undefined; fileName: string; actions: ResultActions }) {
  const { colors } = useSkinTheme();
  const where = line !== undefined ? `Line ${line} (${fileName})` : null;
  return (
    <View role="alert" testID="ConsoleResultError" style={{ gap: 7, paddingHorizontal: 13, paddingVertical: 10, borderRadius: 7, borderWidth: 1, borderColor: colors.statusRed }}>
      <Text variant="code" tone="danger" testID="ConsoleResultErrorText">
        {message}
      </Text>
      {where ? (
        actions.marked ? (
          <Button label={where} emphasis="plain" testID="ConsoleResultLine" accessibilityLabel={`Show line ${line} in the editor`} onPress={actions.onShowLine} />
        ) : (
          <Text variant="small" tone="danger" testID="ConsoleResultLine">
            {where}
          </Text>
        )
      ) : null}
    </View>
  );
}

/** The cards of one result: the headline and what its verdict shows. */
export function ResultCards({ result, actions }: { result: ConsoleResult; actions: ResultActions }) {
  const headline = HEADLINES[result.kind];
  switch (result.kind) {
    case 'accepted':
      return (
        <Stack gap="md">
          <Headline text={headline} tone="success" />
          <Counts result={result} />
          <Text variant="muted" testID="ConsoleResultRuntime">
            {runtimeText(result.runtimeMs)}
          </Text>
          {result.focus ? <Focus focus={result.focus} wrong={false} /> : null}
        </Stack>
      );
    case 'wrong-answer':
      return (
        <Stack gap="md">
          <Headline text={headline} tone="destructive" />
          <Counts result={result} />
          <Focus focus={result.focus} wrong />
        </Stack>
      );
    case 'runtime-error':
    case 'time-limit':
    case 'compile-error':
      return (
        <Stack gap="md">
          <Headline text={headline} tone="destructive" />
          <Counts result={result} />
          <ErrorBox message={result.message} line={result.errorAt?.line} fileName={result.fileName} actions={actions} />
          {result.lastInput ? <LastExecuted input={result.lastInput} actions={actions} /> : null}
          <Stdout text={result.stdout} />
        </Stack>
      );
    case 'custom':
      return (
        <Stack gap="md">
          <Headline text={headline} tone={undefined} />
          <Inputs inputs={result.inputs} id="ConsoleResultInput" />
          <ValueCard id="ConsoleResultOutput" caption="Output" value={jsonText(result.result)} />
          <Stdout text={result.stdout} />
          <Text variant="muted" testID="ConsoleResultRuntime">
            {runtimeText(result.runtimeMs)}
          </Text>
        </Stack>
      );
    case 'run-failed':
      return (
        <Stack gap="sm">
          <Headline text={headline} tone="destructive" />
          <Text variant="code" tone="danger" testID="ConsoleResultErrorText">
            {result.message}
          </Text>
          <Text variant="muted" testID="ConsoleResultHint">
            The code did not run. Try again.
          </Text>
        </Stack>
      );
  }
}
