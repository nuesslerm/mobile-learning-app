import { useSkinTheme, type ButtonLook } from '@lib/skin';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Button, Icon, IconButton, MenuPanel, PlacedText } from '@lib/skin/ui';
import { Platform } from 'react-native';

export type ConsoleActionsProps = {
  variant: 'bar' | 'footer';
  canvas?: boolean;
  onOpen?: () => void;
  onReset: () => void;
  onRun: () => void;
  onSubmit: () => void;
  /** A run is in flight: Run and Submit are off until it answers. */
  pending: boolean;
  /** The problem has no bundled cases: there is nothing to run or submit. */
  noCases: boolean;
  noSelectedCase?: boolean;
};

/** The console's actions in two forms: the bar above the keyboard and the dock (Console, Reset, Run, Submit), the footer inside the sheet (a Reset pill, Run, Submit). */
const ios = Platform.OS === 'ios';
const iosIconSize = ios ? 14 : undefined;
const RESET_CONFIRM = 'ConsoleResetConfirmation';
const RESET_PATH = [RESET_CONFIRM];
const CANVAS_PILL = { backgroundColor: '#101010', borderColor: '#252525', borderWidth: 1 } as const;
const FOOTER_PILL = {
  backgroundColor: '#3a393d',
  backgroundImage: 'linear-gradient(180deg, #424145, #38373b 25%, #3f3e42 90%, #464549)',
  boxShadow: 'inset 0 1px 1px rgba(255,255,255,0.17), inset 0 -1px 1px rgba(255,255,255,0.11)',
} as const;
const FOOTER_SHADOW = { shadowColor: '#777479', shadowOpacity: 0.27, shadowRadius: 13, shadowOffset: { width: 6, height: 9 } } as const;
const SUBMIT_RIM = { borderColor: '#25dd4f', borderWidth: 1 } as const;
const FOOTER_SUBMIT = {
  backgroundColor: '#25c749',
  backgroundImage: 'linear-gradient(180deg, #2ddf57, #25c749 14%, #25c749 86%, #37e861)',
  boxShadow: 'inset 0 1px 1px rgba(130,255,150,0.42), inset 0 -1px 1px rgba(130,255,150,0.38)',
  shadowColor: '#28dc57',
  shadowOpacity: 0.58,
  shadowRadius: 15,
  shadowOffset: { width: 8, height: 7 },
} as const;
const CANVAS_CONTROL = { height: 42, fontSize: 17, color: '#f5f5f7' } as const;

function ConsoleReset({ footer, canvas, onReset }: { footer: boolean; canvas?: boolean; onReset: () => void }) {
  const { colors } = useSkinTheme();
  const testID = footer ? 'ConsoleFooterReset' : 'ConsoleBarReset';
  if (ios) {
    return (
      <MenuPanel
        testID={testID}
        accessibilityLabel="Reset testcases"
        size={canvas ? 42 : 36}
        icon="rotate-ccw"
        trigger={footer ? <PlacedText style={{ fontSize: canvas ? 16 : 13, fontWeight: '500', paddingHorizontal: 7, color: colors.textPrimary }}>Reset</PlacedText> : <Icon name="rotate-ccw" size={canvas ? 19 : 14} color={canvas ? '#f5f5f7' : undefined} systemSymbol={canvas ? 'arrow.counterclockwise' : undefined} />}
        triggerStyle={canvas ? (footer ? { ...FOOTER_PILL, ...FOOTER_SHADOW, minWidth: 76 } : CANVAS_PILL) : { backgroundColor: colors.translucentFill }}
        glassTrigger={canvas && !footer}
        placement={canvas && footer ? "beside" : "above"}
        glass={canvas}
        panelWidth={canvas && footer ? 244 : 224}
        openPath={RESET_PATH}
        items={[{
          kind: 'confirm',
          testID: RESET_CONFIRM,
          label: 'Reset',
          title: 'Reset to sample test cases',
          message: '',
          confirmLabel: 'Reset',
          onConfirm: onReset,
        }]}
      />
    );
  }
  return footer ? (
    <Button label="Reset" testID={testID} emphasis="secondary" shape="pill" accessibilityLabel="Reset testcases" onPress={onReset} />
  ) : (
    <IconButton testID={testID} icon="rotate-ccw" variant="secondary" size="sm" accessibilityLabel="Reset testcases" onPress={onReset} />
  );
}

// Tamagui 2 sized a button from a bare number this way; no radius, so the icon button stays the circle it is.
const numericSize = (height: number): ButtonLook => ({ height, paddingHorizontal: height * 0.25, gap: height * 0.4 });

type ActionProps = { prefix: string; footer: boolean; canvas?: boolean; disabled?: boolean; onPress: () => void };

function RunButton({ prefix, footer, canvas, disabled, onPress }: ActionProps) {
  return (
    <IconButton
      testID={`${prefix}Run`}
      icon="play"
      variant="secondary"
      size={canvas ? undefined : 'sm'}
      look={{
        iconSize: canvas ? 16 : iosIconSize,
        iconFilled: canvas,
        systemSymbol: canvas ? 'play.fill' : undefined,
        glass: !!canvas && !footer,
        ...(canvas ? numericSize(footer ? 40 : 42) : {}),
        hitSlop: canvas && footer ? 2 : undefined,
        style: canvas ? (footer ? { ...FOOTER_PILL, ...FOOTER_SHADOW } : CANVAS_PILL) : undefined,
      }}
      disabled={disabled}
      accessibilityLabel="Run"
      onPress={onPress}
    />
  );
}

function SubmitButton({ prefix, footer, canvas, disabled, onPress }: ActionProps) {
  return (
    <Button
      label="Submit"
      testID={`${prefix}Submit`}
      emphasis="success"
      shape="pill"
      disabled={disabled}
      accessibilityLabel="Submit"
      onPress={onPress}
      look={canvas ? { ...CANVAS_CONTROL, ...(footer ? { height: 40, minWidth: 84, paddingHorizontal: 11, hitSlop: 2 } : { minWidth: 86 }), fontWeight: '600', style: footer ? FOOTER_SUBMIT : { backgroundColor: '#1ec843', ...SUBMIT_RIM } } : undefined}
    />
  );
}

export function ConsoleActions({ variant, canvas, onOpen, onReset, onRun, onSubmit, pending, noCases, noSelectedCase }: ConsoleActionsProps) {
  const footer = variant === 'footer';
  const prefix = footer ? 'ConsoleFooter' : 'ConsoleBar';
  const off = pending || noCases;
  const run = <RunButton prefix={prefix} footer={footer} canvas={canvas} disabled={off || noSelectedCase} onPress={onRun} />;
  const submit = <SubmitButton prefix={prefix} footer={footer} canvas={canvas} disabled={off} onPress={onSubmit} />;
  const hint = noCases ? (
    <Text variant="muted" testID="ConsoleSubmitHint">
      This problem has no bundled cases to run.
    </Text>
  ) : null;
  if (footer) {
    return (
      <Stack gap={6} testID="ConsoleFooter">
        <Row align="center" distribute="between" gap="sm">
          <ConsoleReset footer canvas={canvas} onReset={onReset} />
          <Row align="center" gap="sm">
            {run}
            {submit}
          </Row>
        </Row>
        {hint}
      </Stack>
    );
  }
  return (
    <Row align="center" distribute="between" gap="sm" testID="ConsoleBar">
      <Button
        label="Console"
        testID="ConsoleBarOpen"
        emphasis="secondary"
        shape="pill"
        icon={canvas ? 'square-terminal' : 'terminal'}
        accessibilityLabel="Open console"
        onPress={() => onOpen?.()}
        look={{
          glass: !!canvas,
          iconSize: canvas ? 16 : iosIconSize,
          systemSymbol: canvas ? { name: 'terminal', weight: 'medium' } : undefined,
          ...(canvas ? { ...CANVAS_CONTROL, height: 44, fontSize: 17.5, minWidth: 128, style: CANVAS_PILL } : {}),
        }}
      />
      <Row align="center" gap="sm">
        <ConsoleReset footer={false} canvas={canvas} onReset={onReset} />
        {run}
        {submit}
      </Row>
    </Row>
  );
}
