import { useAnnounceSheet, type AlertDialogProps, type ContentDialogProps, type PageSheetProps, type PromptDialogProps, type SheetHeaderProps, type SheetPagerProps, type SheetProps, type SheetScrollProps } from '@lib/skin';
import { useState, useSyncExternalStore, type ReactNode } from 'react';
import { Modal, Pressable, ScrollView, StyleSheet, Text, TextInput, View, useWindowDimensions } from 'react-native';

import { shadcnPalettes, shadcnRadii, useShadcnScheme } from '../theme/palette';
import { BottomSheet } from './bottomSheet';

const subscribeToHydration = () => () => undefined;

const LOOK = {
  sheet: (c: { sheetSurface: string; borderSubtle: string }) => ({ backgroundColor: c.sheetSurface, borderWidth: 1, borderColor: c.borderSubtle }),
  handle: (c: { borderSubtle: string }) => c.borderSubtle,
  dialog: (c: { bgBase: string; borderSubtle: string }) => ({ backgroundColor: c.bgBase, borderWidth: 1, borderColor: c.borderSubtle, borderRadius: 10 }),
  input: (c: { bgBase: string; borderSubtle: string }) => ({ backgroundColor: c.bgBase, borderWidth: 1, borderColor: c.borderSubtle, borderRadius: 8 }),
  // shadcn buttons: outline for the way out, filled for the answer
  actionButton: (c: { accentBlue: string; statusRed: string; borderSubtle: string }, answer: boolean, destructive?: boolean) =>
    answer ? { borderRadius: 8, backgroundColor: destructive ? c.statusRed : c.accentBlue } : { borderRadius: 8, borderWidth: 1, borderColor: c.borderSubtle },
  confirmInk: (c: { onAccent: string; inkOnFill: string }, destructive?: boolean) => (destructive ? c.inkOnFill : c.onAccent),
};

function useColors() {
  return shadcnPalettes[useShadcnScheme()];
}

export function Sheet(props: SheetProps) {
  const colors = useColors();
  const window = useWindowDimensions();
  const share = (props.snapPoints?.[0] ?? 45) / 100;
  const mounted = useSyncExternalStore(subscribeToHydration, () => true, () => false);
  const announceSheet = useAnnounceSheet();
  if (!props.open || !mounted) return null;
  return (
    <BottomSheet avoidKeyboard onClose={() => props.onOpenChange(false)} style={[styles.sheet, LOOK.sheet(colors), { height: window.height * share }, props.appearance?.surfaceStyle]}>
      {(dismiss) => (
        <View ref={announceSheet} testID={props.testID} accessible={props.accessible} style={styles.fill}>
          {props.handleLabel ? (
            <Pressable testID={`${props.testID}Handle`} accessibilityRole="button" accessibilityLabel={props.handleLabel} onPress={() => dismiss()} style={styles.handle}>
              <View style={[styles.handleBar, { backgroundColor: LOOK.handle(colors) }]} />
            </Pressable>
          ) : null}
          {props.children}
        </View>
      )}
    </BottomSheet>
  );
}

export function SheetScroll(props: SheetScrollProps) {
  return (
    <ScrollView testID={props.testID} contentContainerStyle={[styles.scrolled, props.contentContainerStyle]} keyboardShouldPersistTaps={props.tapsReachControls ? 'handled' : 'never'}>
      {props.children}
    </ScrollView>
  );
}

export function SheetHeader(props: SheetHeaderProps) {
  const colors = useColors();
  return (
    <View testID={props.testID} style={[styles.header, { borderBottomColor: colors.borderSubtle }, props.style]}>
      {props.leading}
      <View style={styles.headerBody}>{props.children}</View>
      {props.trailing}
      {props.onClose ? (
        <Pressable testID={`${props.testID}Close`} accessibilityRole="button" accessibilityLabel="Close" hitSlop={12} onPress={props.onClose} style={styles.action}>
          <Text style={{ color: colors.accentStrong, fontSize: 15 }}>Close</Text>
        </Pressable>
      ) : null}
    </View>
  );
}

export function PageSheet(props: PageSheetProps) {
  const colors = useColors();
  return (
    <Modal visible={props.open} animationType="slide" presentationStyle="pageSheet" onRequestClose={() => props.onOpenChange(false)} onDismiss={props.onDismiss}>
      <View testID={props.testID} style={[styles.page, { backgroundColor: colors.sheetSurface }, props.contentStyle]}>
        {props.children}
      </View>
    </Modal>
  );
}

export function SheetPager(props: SheetPagerProps) {
  const colors = useColors();
  return (
    <View style={styles.fill}>
      <View style={styles.fill}>{props.pages[props.page]?.content}</View>
      <View accessibilityRole="tablist" style={styles.dots}>
        {props.pages.map((page, index) => (
          <Pressable
            key={page.id}
            accessibilityRole="tab"
            accessibilityLabel={page.label}
            accessibilityState={{ selected: index === props.page }}
            hitSlop={10}
            onPress={() => props.onPageChange(index)}
            style={[styles.dot, { backgroundColor: index === props.page ? colors.textPrimary : colors.fillStrong }]}
          />
        ))}
      </View>
    </View>
  );
}

type DialogProps = Pick<AlertDialogProps, 'open' | 'onOpenChange' | 'title' | 'description' | 'modal' | 'testID'> & {
  cancelLabel?: string;
  confirmLabel: string;
  destructive?: boolean;
  onConfirm: () => void;
  children?: ReactNode;
};

function DialogCard({ children, label, testID, role }: { children: ReactNode; label: string; testID: string; role: 'dialog' | 'alertdialog' }) {
  const colors = useColors();
  return (
    <View role={role} aria-label={label} testID={testID} style={[styles.dialog, LOOK.dialog(colors)]}>
      {children}
    </View>
  );
}

function Dialog(props: DialogProps) {
  const colors = useColors();
  if (!props.open) return null;
  const close = () => props.onOpenChange(false);
  const layer = (
    <View style={styles.scrim}>
      <Pressable accessibilityRole="button" accessibilityLabel="Dismiss" onPress={close} style={StyleSheet.absoluteFill} />
      <DialogCard role="alertdialog" label={props.title} testID={props.testID}>
        <Text testID={`${props.testID}-Title`} style={[styles.dialogTitle, { color: colors.textPrimary }]}>
          {props.title}
        </Text>
        {props.description ? (
          <Text testID={`${props.testID}-Description`} style={[styles.dialogText, { color: colors.textMuted }]}>
            {props.description}
          </Text>
        ) : null}
        {props.children}
        <View style={styles.actions}>
          <Pressable accessibilityRole="button" onPress={close} testID={`${props.testID}-Cancel`} style={[styles.action, LOOK.actionButton(colors, false)]}>
            <Text style={[styles.actionLabel, { color: colors.textPrimary }]}>{props.cancelLabel ?? 'Cancel'}</Text>
          </Pressable>
          <Pressable accessibilityRole="button" onPress={props.onConfirm} testID={`${props.testID}-Confirm`} style={[styles.action, LOOK.actionButton(colors, true, props.destructive)]}>
            <Text style={[styles.actionLabel, { color: LOOK.confirmInk(colors, props.destructive) }]}>{props.confirmLabel}</Text>
          </Pressable>
        </View>
      </DialogCard>
    </View>
  );
  if (props.modal === false) return layer;
  return (
    <Modal transparent visible animationType="fade" onRequestClose={close}>
      {layer}
    </Modal>
  );
}

export function AlertDialog(props: AlertDialogProps) {
  return (
    <Dialog
      {...props}
      confirmLabel={props.confirmLabel ?? 'Confirm'}
      onConfirm={() => {
        props.onConfirm();
        props.onOpenChange(false);
      }}
    />
  );
}

export function ContentDialog(props: ContentDialogProps) {
  const colors = useColors();
  if (!props.open) return null;
  const close = () => props.onOpenChange(false);
  return (
    <Modal transparent visible animationType="fade" onRequestClose={close}>
      <View style={styles.scrim}>
        <Pressable accessibilityRole="button" accessibilityLabel="Dismiss" onPress={close} style={StyleSheet.absoluteFill} />
        <DialogCard role="dialog" label={props.title} testID={`${props.testID}-Content`}>
          <Text testID={`${props.testID}-Title`} style={[styles.dialogTitle, { color: colors.textPrimary }]}>
            {props.title}
          </Text>
          {props.subtitle ? (
            <Text testID={`${props.testID}-Subtitle`} style={[styles.dialogText, { color: colors.textMuted }]}>
              {props.subtitle}
            </Text>
          ) : null}
          <ScrollView style={{ maxHeight: props.maxContentHeight ?? 360 }} testID={`${props.testID}-Scroll`}>
            {props.children}
          </ScrollView>
          <View style={styles.actions}>
            {props.actions?.map((action) => (
              <Pressable key={action.testID} accessibilityRole="button" onPress={action.onPress} testID={action.testID} style={[styles.action, LOOK.actionButton(colors, false)]}>
                <Text style={[styles.actionLabel, { color: colors.textPrimary }]}>{action.label}</Text>
              </Pressable>
            ))}
            <Pressable accessibilityRole="button" onPress={close} testID={`${props.testID}-Close`} style={[styles.action, LOOK.actionButton(colors, true)]}>
              <Text style={[styles.actionLabel, { color: LOOK.confirmInk(colors) }]}>{props.closeLabel ?? 'Close'}</Text>
            </Pressable>
          </View>
        </DialogCard>
      </View>
    </Modal>
  );
}

export function PromptDialog(props: PromptDialogProps) {
  const colors = useColors();
  const [value, setValue] = useState(props.initialValue ?? '');
  const submit = () => {
    props.onSubmit(value);
    props.onOpenChange(false);
  };
  return (
    <Dialog {...props} confirmLabel={props.confirmLabel ?? 'Save'} onConfirm={submit}>
      <TextInput
        value={value}
        onChangeText={setValue}
        placeholder={props.placeholder}
        placeholderTextColor={colors.textMuted}
        accessibilityLabel={props.placeholder ?? props.title}
        autoFocus
        onSubmitEditing={submit}
        testID={`${props.testID}-Input`}
        style={[styles.input, LOOK.input(colors), { color: colors.textPrimary }]}
      />
    </Dialog>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  handle: { alignItems: 'center', paddingBottom: 8 },
  handleBar: { width: 36, height: 4, borderRadius: 2 },
  scrolled: { paddingHorizontal: 16 },
  header: { flexDirection: 'row', alignItems: 'center', gap: 12, paddingHorizontal: 16, paddingBottom: 8, borderBottomWidth: StyleSheet.hairlineWidth },
  headerBody: { flex: 1, minWidth: 0 },
  page: { flex: 1, paddingTop: 12, paddingHorizontal: 16 },
  sheet: { borderTopLeftRadius: shadcnRadii.floating, borderTopRightRadius: shadcnRadii.floating, paddingTop: 12 },
  dots: { flexDirection: 'row', gap: 10, justifyContent: 'center', alignItems: 'center', paddingBottom: 22 },
  dot: { width: 6, height: 6, borderRadius: 3 },
  scrim: { ...StyleSheet.absoluteFill, alignItems: 'center', justifyContent: 'center', padding: 24, backgroundColor: 'rgba(0, 0, 0, 0.45)' },
  dialog: { width: '100%', maxWidth: 360, padding: 16, gap: 8 },
  dialogTitle: { fontSize: 17, fontWeight: '600' },
  dialogText: { fontSize: 14, lineHeight: 20 },
  input: { minHeight: 44, paddingHorizontal: 12, fontSize: 15 },
  actions: { flexDirection: 'row', justifyContent: 'flex-end', gap: 12, marginTop: 8 },
  action: { minHeight: 40, paddingHorizontal: 14, justifyContent: 'center' },
  actionLabel: { fontSize: 15, fontWeight: '600' },
});
