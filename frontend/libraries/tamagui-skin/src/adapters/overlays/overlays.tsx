import type { AlertDialogProps, PageSheetProps, PromptDialogProps, SheetPagerProps, SheetProps, SheetScrollProps } from '@lib/skin';
import { AlertDialog as DesignAlertDialog, PageSheet as DesignPageSheet, PromptDialog as DesignPromptDialog, SheetPager as DesignSheetPager } from '@lib/tamagui-design-system';
import { Sheet as DesignSheet } from '@lib/tamagui-design-system/ui/sheet';

export function Sheet(props: SheetProps) {
  return (
    <DesignSheet
      open={props.open}
      onOpenChange={props.onOpenChange}
      snapPoints={props.snapPoints}
      handleLabel={props.handleLabel}
      {...(props.accessible === undefined ? {} : { accessible: props.accessible })}
      testID={props.testID}
    >
      {props.children}
    </DesignSheet>
  );
}

export function SheetScroll(props: SheetScrollProps) {
  return (
    <DesignSheet.ScrollView testID={props.testID} {...(props.tapsReachControls ? { keyboardShouldPersistTaps: 'handled' as const } : {})}>
      {props.children}
    </DesignSheet.ScrollView>
  );
}

export function PageSheet(props: PageSheetProps) {
  return (
    <DesignPageSheet open={props.open} onOpenChange={props.onOpenChange} onDismiss={props.onDismiss} testID={props.testID}>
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
