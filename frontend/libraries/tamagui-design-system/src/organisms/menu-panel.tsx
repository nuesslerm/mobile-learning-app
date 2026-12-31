import { MenuTouchCaptureContext } from '@lib/navigation';
import { GlassView, isGlassEffectAPIAvailable, isLiquidGlassAvailable } from 'expo-glass-effect';
import type { LucideIcon } from 'lucide-react-native';
import { useContext, useRef, useState, type ComponentRef, type ReactElement, type ReactNode } from 'react';
import {
  Modal,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  Text as RNText,
  useWindowDimensions,
  View,
  type StyleProp,
  type ViewStyle,
} from 'react-native';

import { Check, ChevronDown, ChevronRight } from '../core/icons';
import { useTheme } from '../core/primitives';
import { GlassControlBackground, supportsGlassControl } from '../atoms/glass-control-background';
import { Icon } from '../atoms/icon';
import { MenuPanelPopover, supportsMenuPanelPopover } from './menu-panel-popover';

import {
  menuNavigation,
  resolveMenuView,
  ROOT_PATH,
  type MenuNavigationAction,
  type MenuPath,
} from './native-header/header-menu-navigation';
import {
  isActionNode,
  type MenuActionNode,
  type MenuConfirmNode,
  type MenuNode,
} from './native-header/header-menu-spec';

export type MenuPanelProps = {
  icon: LucideIcon;
  accessibilityLabel: string;
  items: MenuNode[];
  /** Matches the control size of the sibling actions in the header pill. */
  size: number;
  testID: string;
  trigger?: ReactNode;
  triggerStyle?: StyleProp<ViewStyle>;
  glassTrigger?: boolean;
  placement?: 'above' | 'below' | 'beside' | 'overlap';
  glass?: boolean;
  openPath?: MenuPath;
  panelWidth?: number;
  panelRadius?: number;
};

const PANEL_WIDTH = 288;
const EDGE = 8;
const GAP = 6;
const FALLBACK_TOP = 96;

type Colors = {
  surface: string;
  border: string;
  label: string;
  muted: string;
  pressed: string;
  destructive: string;
  popoverButton: string;
  scrim: string;
};

type Columns = { checks: boolean; icons: boolean };
type Anchor = { x: number; y: number; width: number; height: number };

function leaves(nodes: readonly MenuNode[]): MenuNode[] {
  return nodes.flatMap((node) =>
    node.kind === 'section' ? leaves(node.items) : [node]
  );
}

function columnsOf(nodes: readonly MenuNode[]): Columns {
  const rows = leaves(nodes);
  return {
    checks: rows.some((row) => isActionNode(row) && row.checked !== undefined),
    icons: rows.some((row) => row.kind !== 'section' && row.icon !== undefined),
  };
}

type RowProps = {
  testID: string;
  label: string;
  detail?: string;
  icon?: LucideIcon;
  checked?: boolean;
  destructive?: boolean;
  disabled?: boolean;
  trailing?: LucideIcon;
  bold?: boolean;
  columns: Columns;
  colors: Colors;
  onPress?: () => void;
};

function MenuRow({
  testID,
  label,
  detail,
  icon,
  checked,
  destructive,
  disabled,
  trailing,
  bold,
  columns,
  colors,
  onPress,
}: RowProps) {
  return (
    <Pressable
      testID={testID}
      accessibilityRole={checked === undefined ? 'button' : 'checkbox'}
      aria-label={label}
      aria-checked={checked}
      accessibilityState={{ disabled }}
      disabled={disabled}
      onPress={onPress}
      style={({ pressed: isPressed }) => [
        styles.row,
        disabled && styles.rowDisabled,
        isPressed && !disabled && { backgroundColor: colors.pressed },
      ]}
    >
      {columns.checks ? (
        <View testID={`${testID}Check`} style={styles.rowCheck}>
          {checked ? <Icon as={Check} size={17} /> : null}
        </View>
      ) : null}
      {columns.icons ? (
        <View style={styles.rowIcon}>
          {icon ? <Icon as={icon} size={19} /> : null}
        </View>
      ) : null}
      <View style={styles.rowText}>
        <RNText
          numberOfLines={1}
          style={[
            styles.rowLabel,
            bold && styles.rowLabelBold,
            { color: destructive ? colors.destructive : colors.label },
          ]}
        >
          {label}
        </RNText>
        {detail ? (
          <RNText
            numberOfLines={1}
            style={[styles.rowDetail, { color: colors.muted }]}
          >
            {detail}
          </RNText>
        ) : null}
      </View>
      {trailing ? (
        <View style={styles.rowTrailing}>
          <Icon as={trailing} size={17} color="color11" />
        </View>
      ) : null}
    </Pressable>
  );
}

function ConfirmCard({
  node,
  colors,
  popover,
  onConfirm,
}: {
  node: MenuConfirmNode;
  colors: Colors;
  popover: boolean;
  onConfirm: () => void;
}) {
  return (
    <View testID={`${node.testID}Card`} style={[styles.confirm, popover && styles.popoverConfirm]}>
      <RNText style={[styles.confirmTitle, popover && styles.popoverConfirmTitle, { color: colors.label }]}>
        {node.title}
      </RNText>
      {node.message ? <RNText style={[styles.confirmMessage, { color: colors.muted }]}>{node.message}</RNText> : null}
      <Pressable
        testID={`${node.testID}Confirm`}
        accessibilityRole="button"
        aria-label={node.confirmLabel}
        onPress={onConfirm}
        style={({ pressed: isPressed }) => [
          styles.confirmButton,
          { backgroundColor: isPressed ? colors.pressed : popover ? colors.popoverButton : colors.border },
        ]}
      >
        <RNText style={[styles.confirmLabel, popover && styles.popoverConfirmLabel, { color: colors.destructive }]}>
          {node.confirmLabel}
        </RNText>
      </Pressable>
    </View>
  );
}

/**
 * The editor-style menu behind a header control on Android and web, drawn by the app because those platforms have no system pull-down menu.
 * It reads the same tree the iOS header turns into a UIMenu: a toggle keeps the panel open and flips its checkmark, a submenu replaces the list
 * in place under a header row that goes back, a pick inside a submenu returns to the root, and a confirm row becomes a one-button card.
 * A modal card under the trigger, mounted only while open (a portal cannot render on the server), so an outside tap closes it and nothing depends on a popover library's collision logic inside a header.
 */
export { MenuTouchCaptureContext };

/** The panel as a card in its own window over the page, whose dimmed rest closes it. */
function MenuCard({ testID, open, width, maxHeight, radius, position, glass, colors, onClose, onDismiss, children }: {
  testID: string;
  open: boolean;
  width: number;
  maxHeight: number;
  radius: number;
  position: CardPosition;
  glass: boolean;
  colors: Colors;
  onClose: () => void;
  onDismiss: () => void;
  children: ReactNode;
}) {
  const captureTouch = useContext(MenuTouchCaptureContext);
  return (
    <Modal
      visible={open}
      transparent
      onDismiss={onDismiss}
      animationType="none"
      onRequestClose={onClose}
      statusBarTranslucent
    >
      <Pressable
        testID={`${testID}Backdrop`}
        accessibilityLabel="Close menu"
        onPress={onClose}
        style={[styles.backdrop, { backgroundColor: glass ? 'transparent' : colors.scrim }]}
      />
      <View
        onStartShouldSetResponderCapture={captureTouch}
        testID={`${testID}Content`}
        style={[
          styles.card,
          {
            width,
            maxHeight,
            borderRadius: radius,
            ...position,
            backgroundColor: glass ? 'transparent' : colors.surface,
            borderColor: colors.border,
          },
        ]}
      >
        {glass ? (
          <GlassView pointerEvents="none" glassEffectStyle="regular" tintColor="rgba(20,20,22,0.45)" style={[styles.glassCard, { borderRadius: radius }]} />
        ) : null}
        <ScrollView testID={`${testID}Scroll`} nestedScrollEnabled showsVerticalScrollIndicator={false} bounces={false}>
          {children}
        </ScrollView>
      </View>
    </Modal>
  );
}

const drawsGlass = () => Platform.OS === 'ios' && isLiquidGlassAvailable() && isGlassEffectAPIAvailable();

function useMenuColors(): Colors {
  const theme = useTheme();
  return {
    surface: theme.color2?.val ?? '#1c1c1e',
    border: theme.borderColor?.val ?? 'rgba(128,128,128,0.35)',
    label: theme.color?.val ?? '#ffffff',
    muted: theme.color11?.val ?? 'rgba(160,160,160,1)',
    pressed: theme.color5?.val ?? 'rgba(128,128,128,0.2)',
    destructive: theme.destructive?.val ?? '#ff453a',
    popoverButton: 'rgba(128,128,128,0.28)',
    scrim: 'rgba(0,0,0,0.28)',
  };
}

type CardPosition = { left: number; bottom: number } | { right: number; top: number } | { right: number; bottom: number };

/** Where the card stands in the window: on the asked side of its trigger, or near the top right while the trigger is not measured. */
function cardPosition(anchor: Anchor | null, placement: NonNullable<MenuPanelProps['placement']>, width: number, window: { width: number; height: number }): CardPosition {
  if (!anchor) return { right: EDGE + 4, ...(placement === 'below' ? { top: FALLBACK_TOP } : { bottom: FALLBACK_TOP }) };
  const end = anchor.x + anchor.width;
  if (placement === 'beside' && end + GAP * 2 + width + EDGE <= window.width) {
    return { left: end + GAP * 2, bottom: Math.max(EDGE, window.height - anchor.y - anchor.height - 20) };
  }
  const right = Math.min(window.width - width - EDGE, Math.max(EDGE, window.width - end));
  if (placement === 'below') return { right, top: anchor.y + anchor.height + GAP };
  const gap = placement === 'overlap' ? -anchor.height - GAP : GAP;
  return { right, bottom: Math.max(EDGE, window.height - anchor.y + gap) };
}

export function MenuPanel({
  icon,
  accessibilityLabel,
  items,
  size,
  testID,
  trigger,
  triggerStyle,
  glassTrigger = true,
  placement = 'below',
  glass = false,
  openPath = ROOT_PATH,
  panelWidth = PANEL_WIDTH,
  panelRadius = 20,
}: MenuPanelProps) {
  const [open, setOpen] = useState(false);
  const [afterDismiss, setAfterDismiss] = useState<(() => void) | null>(null);
  const [path, setPath] = useState<MenuPath>(ROOT_PATH);
  const [anchor, setAnchor] = useState<Anchor | null>(null);
  const triggerRef = useRef<ComponentRef<typeof Pressable>>(null);
  const { width: windowWidth, height: windowHeight } = useWindowDimensions();
  const colors = useMenuColors();

  const view = resolveMenuView(items, path);
  const nativePopover = (placement === 'above' || placement === 'beside') && glass && supportsMenuPanelPopover();
  const nativeGlassTrigger = glassTrigger && supportsGlassControl();

  function go(action: MenuNavigationAction) {
    setPath((current) => menuNavigation(current, action));
  }

  function openPanel() {
    if (!nativePopover) {
      triggerRef.current?.measureInWindow((x, y, width, height) => {
        setAnchor(width > 0 ? { x, y, width, height } : null);
      });
    }
    setPath(openPath);
    setOpen(true);
  }

  function closePanel() {
    setOpen(false);
    go({ type: 'close' });
  }

  function pressAction(node: MenuActionNode) {
    if (node.keepOpen) {
      node.onPress();
      go({ type: 'pick' });
      return;
    }
    // Close before acting: several of these navigate, and a panel still mounted over a replaced screen floats above the wrong route.
    if (node.afterDismiss && Platform.OS === 'ios' && !nativePopover) {
      setAfterDismiss(() => node.onPress);
      closePanel();
      return;
    }
    closePanel();
    node.onPress();
  }

  function renderList(
    nodes: readonly MenuNode[],
    columns: Columns
  ): ReactNode[] {
    return nodes.map((node, index) => {
      if (node.kind === 'section') {
        return (
          <View
            key={node.testID}
            testID={node.testID}
            style={[
              styles.section,
              index > 0 && {
                borderTopWidth: StyleSheet.hairlineWidth,
                borderTopColor: colors.border,
              },
            ]}
          >
            {node.title ? (
              <RNText style={[styles.sectionTitle, { color: colors.muted }]}>
                {node.title}
              </RNText>
            ) : null}
            {renderList(node.items, columns)}
          </View>
        );
      }
      if (isActionNode(node)) {
        return (
          <MenuRow
            key={node.testID}
            testID={node.testID}
            label={node.label}
            detail={node.detail}
            icon={node.icon}
            checked={node.checked}
            destructive={node.destructive}
            disabled={node.disabled}
            columns={columns}
            colors={colors}
            onPress={() => pressAction(node)}
          />
        );
      }
      return (
        <MenuRow
          key={node.testID}
          testID={node.testID}
          label={node.label}
          icon={node.icon}
          destructive={node.kind === 'submenu' ? node.destructive : undefined}
          trailing={ChevronRight}
          columns={columns}
          colors={colors}
          onPress={() => go({ type: 'open', id: node.testID })}
        />
      );
    });
  }

  function renderView(): ReactElement {
    if (view.kind === 'confirm') {
      return (
        <ConfirmCard
          node={view.node}
          colors={colors}
          popover={nativePopover}
          onConfirm={() => {
            closePanel();
            view.node.onConfirm();
          }}
        />
      );
    }
    const list = renderList(view.items, columnsOf(view.items));
    if (!view.header) return <View style={styles.list}>{list}</View>;
    return (
      <View style={styles.list}>
        <MenuRow
          testID={`${view.header.testID}Header`}
          label={view.header.label}
          icon={view.header.icon}
          trailing={ChevronDown}
          bold
          columns={{ checks: false, icons: view.header.icon !== undefined }}
          colors={colors}
          onPress={() => go({ type: 'back' })}
        />
        <View style={[styles.divider, { backgroundColor: colors.border }]} />
        {list}
      </View>
    );
  }

  const width = Math.min(panelWidth, windowWidth - 2 * EDGE);
  const nativeGlass = glass && drawsGlass();
  const position = cardPosition(anchor, placement, width, { width: windowWidth, height: windowHeight });

  // The card must fit the room left on its side of the trigger; a longer list scrolls inside it.
  const maxHeight = 'top' in position
    ? windowHeight - position.top - EDGE
    : windowHeight - position.bottom - EDGE - FALLBACK_TOP / 2;

  const buttonStyle = [
    styles.trigger,
    trigger ? { minWidth: size, height: size, paddingHorizontal: 4 } : { width: size, height: size },
    triggerStyle,
    nativeGlassTrigger && styles.glassTrigger,
  ];

  const triggerButton = (
    <Pressable
      ref={triggerRef}
      testID={testID}
      accessibilityRole="button"
      aria-label={accessibilityLabel}
      aria-expanded={open}
      onPress={openPanel}
      style={({ pressed: isPressed }) => [buttonStyle, isPressed && { backgroundColor: colors.pressed }]}
    >
      {nativeGlassTrigger ? <GlassControlBackground interactive /> : null}
      {trigger ?? <Icon as={icon} size={19} />}
    </Pressable>
  );

  if (nativePopover) {
    return <MenuPanelPopover trigger={triggerButton} content={renderView()} width={width} open={open} placement={placement} onClose={closePanel} />;
  }

  return (
    <>
      {triggerButton}
      {open || afterDismiss ? (
        <MenuCard
          testID={testID}
          open={open}
          width={width}
          maxHeight={maxHeight}
          radius={panelRadius}
          position={position}
          glass={nativeGlass}
          colors={colors}
          onClose={closePanel}
          onDismiss={() => {
            setAfterDismiss(null);
            afterDismiss?.();
          }}
        >
          {renderView()}
        </MenuCard>
      ) : null}
    </>
  );
}

const styles = StyleSheet.create({
  trigger: {
    alignItems: 'center',
    justifyContent: 'center',
    borderRadius: 9999,
  },
  backdrop: StyleSheet.absoluteFill,
  glassTrigger: { backgroundColor: 'transparent', borderWidth: 0 },
  card: {
    position: 'absolute',
    borderRadius: 20,
    borderWidth: StyleSheet.hairlineWidth,
    overflow: 'hidden',
    shadowColor: '#000',
    shadowOpacity: 0.28,
    shadowRadius: 24,
    shadowOffset: { width: 0, height: 10 },
    elevation: 16,
  },
  glassCard: { ...StyleSheet.absoluteFill, borderRadius: 20 },
  list: { paddingVertical: 6 },
  divider: { height: StyleSheet.hairlineWidth, marginVertical: 4 },
  row: {
    flexDirection: 'row',
    alignItems: 'center',
    paddingHorizontal: 16,
    paddingVertical: 11,
    minHeight: 48,
  },
  rowDisabled: { opacity: 0.4 },
  rowCheck: { width: 26, alignItems: 'flex-start', justifyContent: 'center' },
  rowIcon: { width: 32, alignItems: 'flex-start', justifyContent: 'center' },
  // minWidth:0 lets numberOfLines truncate instead of stretching the row past the card.
  rowText: { flex: 1, minWidth: 0 },
  rowTrailing: {
    marginLeft: 8,
    alignItems: 'flex-end',
    justifyContent: 'center',
  },
  rowLabel: { fontSize: 17, fontWeight: '400' },
  rowLabelBold: { fontWeight: '600' },
  rowDetail: { fontSize: 13, marginTop: 1 },
  section: { paddingTop: 4, marginTop: 4 },
  sectionTitle: { fontSize: 13, paddingHorizontal: 16, paddingVertical: 6 },
  confirm: { padding: 20, gap: 6 },
  confirmTitle: { fontSize: 17, fontWeight: '600' },
  confirmMessage: { fontSize: 15, marginBottom: 12 },
  confirmButton: {
    minHeight: 50,
    borderRadius: 25,
    alignItems: 'center',
    justifyContent: 'center',
  },
  confirmLabel: { fontSize: 17, fontWeight: '600' },
  popoverConfirm: { padding: 16, gap: 16 },
  popoverConfirmTitle: { paddingHorizontal: 14, paddingTop: 8, maxWidth: 170, fontWeight: '400', lineHeight: 24 },
  popoverConfirmLabel: { fontWeight: '500' },
});
