import { useAnnounceSheet, type AlertDialogProps, type ContentDialogProps, type PageSheetProps, type PromptDialogProps, type SheetHeaderProps, type SheetPagerProps, type SheetProps, type SheetScrollProps } from '@lib/skin';
import { useState, useSyncExternalStore, type ReactNode } from 'react';
import { Modal, Pressable, ScrollView, StyleSheet, Text, TextInput, View, useWindowDimensions } from 'react-native';

import { homeRadii, homeSpacing } from '../appearance';
import { BottomSheet } from '../BottomSheet';
import { useChatPalette } from '../chatPalette';

const subscribeToHydration = () => () => undefined;

export function Sheet(props: SheetProps) {
  const colors = useChatPalette();
  const window = useWindowDimensions();
  const share = (props.snapPoints?.[0] ?? 45) / 100;
  const mounted = useSyncExternalStore(subscribeToHydration, () => true, () => false);
  const announceSheet = useAnnounceSheet();
  if (!props.open || !mounted) return null;
  return (
    <BottomSheet
      avoidKeyboard
      onClose={() => props.onOpenChange(false)}
      style={[styles.sheet, { height: window.height * share, backgroundColor: colors.sheetSurface }, props.appearance?.surfaceStyle]}
    >
      {(dismiss) => (
        <View ref={announceSheet} testID={props.testID} accessible={props.accessible} style={styles.fill}>
          {props.handleLabel ? (
            <Pressable testID={`${props.testID}Handle`} accessibilityRole="button" accessibilityLabel={props.handleLabel} onPress={() => dismiss()} style={styles.handle}>
              <View style={[styles.handleBar, { backgroundColor: colors.borderSubtle }]} />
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
  const colors = useChatPalette();
  return (
    <View testID={props.testID} style={[styles.header, { borderBottomColor: colors.borderSubtle }, props.style]}>
      {props.leading}
      <View style={styles.headerBody}>{props.children}</View>
      {props.trailing}
      {props.onClose ? (
        <Pressable testID={`${props.testID}Close`} accessibilityRole="button" accessibilityLabel="Close" hitSlop={12} onPress={props.onClose} style={styles.action}>
          <Text style={{ color: colors.accentBlue, fontSize: 15 }}>Close</Text>
        </Pressable>
      ) : null}
    </View>
  );
}

export function PageSheet(props: PageSheetProps) {
  const colors = useChatPalette();
  return (
    <Modal visible={props.open} animationType="slide" presentationStyle="pageSheet" onRequestClose={() => props.onOpenChange(false)} onDismiss={props.onDismiss}>
      <View testID={props.testID} style={[styles.page, { backgroundColor: colors.sheetSurface }, props.contentStyle]}>
        {props.children}
      </View>
    </Modal>
  );
}

export function SheetPager(props: SheetPagerProps) {
  const colors = useChatPalette();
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
            style={[styles.dot, { backgroundColor: index === props.page ? colors.textPrimary : colors.translucentFill }]}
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

/** Orca's one dialog: a raised card in the middle of a dimmed screen, the way out on the left, the answer on the right. */
function Dialog(props: DialogProps) {
  const colors = useChatPalette();
  if (!props.open) return null;
  const close = () => props.onOpenChange(false);
  const layer = (
    <View style={styles.scrim}>
      <Pressable accessibilityRole="button" accessibilityLabel="Dismiss" onPress={close} style={StyleSheet.absoluteFill} />
      <View role="alertdialog" aria-label={props.title} testID={props.testID} style={[styles.dialog, { backgroundColor: colors.bgRaised, borderColor: colors.borderSubtle }]}>
        <Text testID={`${props.testID}-Title`} style={[styles.dialogTitle, { color: colors.textPrimary }]}>
          {props.title}
        </Text>
        {props.description ? (
          <Text testID={`${props.testID}-Description`} style={[styles.dialogText, { color: colors.textSecondary }]}>
            {props.description}
          </Text>
        ) : null}
        {props.children}
        <View style={styles.actions}>
          <Pressable accessibilityRole="button" onPress={close} testID={`${props.testID}-Cancel`} style={styles.action}>
            <Text style={[styles.actionLabel, { color: colors.textSecondary }]}>{props.cancelLabel ?? 'Cancel'}</Text>
          </Pressable>
          <Pressable accessibilityRole="button" onPress={props.onConfirm} testID={`${props.testID}-Confirm`} style={styles.action}>
            <Text style={[styles.actionLabel, { color: props.destructive ? colors.statusRed : colors.accentBlue }]}>{props.confirmLabel}</Text>
          </Pressable>
        </View>
      </View>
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
  const colors = useChatPalette();
  if (!props.open) return null;
  const close = () => props.onOpenChange(false);
  return (
    <Modal transparent visible animationType="fade" onRequestClose={close}>
      <View style={styles.scrim}>
        <Pressable accessibilityRole="button" accessibilityLabel="Dismiss" onPress={close} style={StyleSheet.absoluteFill} />
        <View role="dialog" aria-label={props.title} testID={`${props.testID}-Content`} style={[styles.dialog, { backgroundColor: colors.bgRaised, borderColor: colors.borderSubtle }]}>
          <Text testID={`${props.testID}-Title`} style={[styles.dialogTitle, { color: colors.textPrimary }]}>
            {props.title}
          </Text>
          {props.subtitle ? (
            <Text testID={`${props.testID}-Subtitle`} style={[styles.dialogText, { color: colors.textSecondary }]}>
              {props.subtitle}
            </Text>
          ) : null}
          <ScrollView style={{ maxHeight: props.maxContentHeight ?? 360 }} testID={`${props.testID}-Scroll`}>
            {props.children}
          </ScrollView>
          <View style={styles.actions}>
            {props.actions?.map((action) => (
              <Pressable key={action.testID} accessibilityRole="button" onPress={action.onPress} testID={action.testID} style={styles.action}>
                <Text style={[styles.actionLabel, { color: colors.textSecondary }]}>{action.label}</Text>
              </Pressable>
            ))}
            <Pressable accessibilityRole="button" onPress={close} testID={`${props.testID}-Close`} style={styles.action}>
              <Text style={[styles.actionLabel, { color: colors.accentBlue }]}>{props.closeLabel ?? 'Close'}</Text>
            </Pressable>
          </View>
        </View>
      </View>
    </Modal>
  );
}

export function PromptDialog(props: PromptDialogProps) {
  const colors = useChatPalette();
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
        style={[styles.input, { color: colors.textPrimary, backgroundColor: colors.bgBase, borderColor: colors.borderSubtle }]}
      />
    </Dialog>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  handle: { alignItems: 'center', paddingBottom: homeSpacing.sm },
  handleBar: { width: 36, height: 4, borderRadius: 2 },
  scrolled: { paddingHorizontal: homeSpacing.lg },
  header: { flexDirection: 'row', alignItems: 'center', gap: homeSpacing.md, paddingHorizontal: homeSpacing.lg, paddingBottom: homeSpacing.sm, borderBottomWidth: StyleSheet.hairlineWidth },
  headerBody: { flex: 1, minWidth: 0 },
  page: { flex: 1, paddingTop: homeSpacing.md, paddingHorizontal: homeSpacing.lg },
  sheet: { borderTopLeftRadius: 22, borderTopRightRadius: 22, paddingTop: homeSpacing.md },
  dots: { flexDirection: 'row', gap: 10, justifyContent: 'center', alignItems: 'center', paddingBottom: 22 },
  dot: { width: 6, height: 6, borderRadius: 3 },
  scrim: { ...StyleSheet.absoluteFill, alignItems: 'center', justifyContent: 'center', padding: homeSpacing.xl, backgroundColor: 'rgba(0, 0, 0, 0.45)' },
  dialog: { width: '100%', maxWidth: 360, padding: homeSpacing.lg, gap: homeSpacing.sm, borderRadius: homeRadii.surface, borderWidth: StyleSheet.hairlineWidth },
  dialogTitle: { fontSize: 17, fontWeight: '600' },
  dialogText: { fontSize: 14, lineHeight: 20 },
  input: { minHeight: 44, paddingHorizontal: homeSpacing.md, borderRadius: homeRadii.control, borderWidth: StyleSheet.hairlineWidth, fontSize: 15 },
  actions: { flexDirection: 'row', justifyContent: 'flex-end', gap: homeSpacing.lg, marginTop: homeSpacing.sm },
  action: { minHeight: 44, justifyContent: 'center' },
  actionLabel: { fontSize: 15, fontWeight: '600' },
});
