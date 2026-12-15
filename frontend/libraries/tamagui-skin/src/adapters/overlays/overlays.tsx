import { useAnnounceSheet } from '@lib/skin';
import type { AlertDialogProps, ContentDialogProps, PageSheetProps, PromptDialogProps, SheetHeaderProps, SheetPagerProps, SheetProps, SheetScrollProps } from '@lib/skin';
import {
  AlertDialog as DesignAlertDialog,
  AlertDialogAction,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Button,
  PageSheet as DesignPageSheet,
  PromptDialog as DesignPromptDialog,
  SheetPager as DesignSheetPager,
} from '@lib/tamagui-design-system';
import { ScrollView } from 'react-native';
import { Sheet as DesignSheet, SheetHeader as DesignSheetHeader } from '@lib/tamagui-design-system/organisms/sheet';

export function Sheet(props: SheetProps) {
  return (
    <DesignSheet
      open={props.open}
      onOpenChange={props.onOpenChange}
      onClosed={props.onClosed}
      snapPoints={props.snapPoints}
      handleLabel={props.handleLabel}
      {...(props.accessible === undefined ? {} : { accessible: props.accessible })}
      {...(props.dragsFromContent === false ? { disableContentPanningGesture: true } : {})}
      {...(props.keyboardOverlay === undefined ? {} : { keyboardOverlay: props.keyboardOverlay })}
      {...sheetLook(props.appearance)}
      testID={props.testID}
    >
      {props.children}
    </DesignSheet>
  );
}

// Only what the screen named is handed on: an undefined prop would replace the design system's own default.
function sheetLook(look: SheetProps['appearance']) {
  if (!look) return {};
  const named = {
    cornerRadius: look.cornerRadius,
    bottomCornerRadius: look.bottomCornerRadius,
    floating: look.floating ? true : undefined,
    floatingHorizontalInset: look.floating?.horizontalInset,
    floatingBottomInset: look.floating?.bottomInset,
    backdrop: look.backdrop,
    backdropOpacity: look.backdropOpacity,
    contentStyle: look.surfaceStyle,
    handleIndicatorStyle: look.handleStyle,
    glassColorScheme: look.glass?.scheme,
    glassTintColor: look.glass?.tint,
    glassOverlayColor: look.glass?.overlay,
  };
  return Object.fromEntries(Object.entries(named).filter(([, value]) => value !== undefined)) as Partial<typeof named>;
}

export function SheetHeader(props: SheetHeaderProps) {
  return (
    <DesignSheetHeader testID={props.testID} onClose={props.onClose} leading={props.leading} trailing={props.trailing} style={props.style}>
      {props.children}
    </DesignSheetHeader>
  );
}

export function SheetScroll(props: SheetScrollProps) {
  return (
    <DesignSheet.ScrollView
      testID={props.testID}
      contentContainerStyle={props.contentContainerStyle}
      {...(props.tapsReachControls ? { keyboardShouldPersistTaps: 'handled' as const } : {})}
      {...(props.automaticallyAdjustKeyboardInsets ? { automaticallyAdjustKeyboardInsets: true } : {})}
    >
      {props.children}
    </DesignSheet.ScrollView>
  );
}

export function PageSheet(props: PageSheetProps) {
  return (
    <DesignPageSheet open={props.open} onOpenChange={props.onOpenChange} onDismiss={props.onDismiss} contentStyle={props.contentStyle} testID={props.testID}>
      {props.children}
    </DesignPageSheet>
  );
}

export function SheetPager(props: SheetPagerProps) {
  return <DesignSheetPager pages={props.pages} page={props.page} onPageChange={props.onPageChange} />;
}

export function AlertDialog(props: AlertDialogProps) {
  return (
    <DesignAlertDialog
      open={props.open}
      onOpenChange={props.onOpenChange}
      title={props.title}
      description={props.description}
      confirmLabel={props.confirmLabel}
      cancelLabel={props.cancelLabel}
      destructive={props.destructive}
      onConfirm={props.onConfirm}
      modal={props.modal}
      testID={props.testID}
    />
  );
}

export function PromptDialog(props: PromptDialogProps) {
  return (
    <DesignPromptDialog
      open={props.open}
      onOpenChange={props.onOpenChange}
      title={props.title}
      description={props.description}
      initialValue={props.initialValue}
      placeholder={props.placeholder}
      confirmLabel={props.confirmLabel}
      onSubmit={props.onSubmit}
      modal={props.modal}
      testID={props.testID}
    />
  );
}

export function ContentDialog(props: ContentDialogProps) {
  const close = () => props.onOpenChange(false);
  // counted as an open sheet, so the keyboard's rail and the like step back while it is up
  const announceSheet = useAnnounceSheet();
  return (
    <DesignAlertDialog open={props.open} onOpenChange={props.onOpenChange}>
      <AlertDialogContent testID={`${props.testID}-Content`}>
        <AlertDialogHeader>
          <AlertDialogTitle testID={`${props.testID}-Title`}>{props.title}</AlertDialogTitle>
          {props.subtitle ? <AlertDialogDescription testID={`${props.testID}-Subtitle`}>{props.subtitle}</AlertDialogDescription> : null}
        </AlertDialogHeader>
        <ScrollView ref={props.open ? announceSheet : undefined} style={{ maxHeight: props.maxContentHeight ?? 360 }} testID={`${props.testID}-Scroll`}>
          {props.children}
        </ScrollView>
        <AlertDialogFooter flexWrap="wrap">
          {props.actions?.map((action) => (
            <Button key={action.testID} variant={action.emphasis} onPress={action.onPress} testID={action.testID}>
              {action.label}
            </Button>
          ))}
          <AlertDialogAction onPress={close} testID={`${props.testID}-Close`}>
            {props.closeLabel ?? 'Close'}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </DesignAlertDialog>
  );
}
