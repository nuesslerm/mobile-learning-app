// Public API of the Tamagui design system.
//
// What is NOT here, and why: no `cn`, because there are no class strings to
// merge; no `DebugOverlayNode`, because that exists to serve app #1's
// testID-inventory tooling which this app is exempt from; no depth/3D
// exports, because that grammar is the thing being replaced.

export { View, type ViewProps } from './atoms/view';
export { Text, type TextProps } from './atoms/text';
export { Icon, type IconProps } from './atoms/icon';
export { Separator, type SeparatorProps } from './atoms/separator';
export { Spinner, type SpinnerProps } from './atoms/spinner';
export { Button, type ButtonProps, type ButtonVariant } from './atoms/button';
export { IconButton, type IconButtonProps } from './atoms/icon-button';
export { Badge, type BadgeProps } from './atoms/badge';
export {
  Card,
  CardContent,
  CardHeader,
  type CardContentProps,
  type CardHeaderProps,
  type CardProps,
} from './molecules/card';
export { Chip, type ChipProps } from './atoms/chip';
export { CodeBlock, type CodeBlockProps } from './molecules/code-block';
export { ListItem, type ListItemProps } from './molecules/list-item';
export {
  SegmentedControl,
  type SegmentedControlProps,
} from './molecules/segmented-control';
export { Switch, type SwitchProps } from './atoms/switch';
export { UnderlineTabs, type UnderlineTabsProps } from './molecules/underline-tabs';
export { RangePills, type RangePillsProps } from './molecules/range-pills';
export {
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
  type TabsContentProps,
  type TabsListProps,
  type TabsProps,
  type TabsTriggerProps,
} from './molecules/Tabs';
export {
  ToggleGroup,
  ToggleGroupItem,
  type ToggleGroupItemProps,
  type ToggleGroupProps,
} from './molecules/ToggleGroup';
export { Textarea, type TextareaProps } from './atoms/Textarea';
export { TextField, type TextFieldProps, BareInput, Input, Label } from './atoms/text-field';
export {
  Admonition,
  type AdmonitionProps,
  type AdmonitionVariant,
} from './molecules/Admonition';
export { StatTile, type StatTileProps } from './molecules/StatTile';
export {
  AlertDialog,
  AlertDialogAction,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  type AlertDialogActionProps,
  type AlertDialogContentProps,
  type AlertDialogDescriptionProps,
  type AlertDialogFooterProps,
  type AlertDialogHeaderProps,
  type AlertDialogProps,
  type AlertDialogTitleProps,
} from './organisms/alert-dialog';
export { PromptDialog, type PromptDialogProps } from './organisms/prompt-dialog';
export { useOpenSheetStore } from './core/lib/openSheetStore';
export { InsetGroup, type InsetGroupProps } from './molecules/inset-group';
export {
  ComposerBase,
  useAutoGrowInput,
  type ComposerBaseProps,
} from './organisms/composer-base';
export { Markdown, type MarkdownProps } from './organisms/markdown';
export {
  DiffView,
  type DiffViewProps,
  type ParsedDiffFile,
  type ParsedDiffHunk,
  type ParsedDiffLine,
} from './organisms/diff-view';
export {
  ScreenHeader,
  useScreenHeaderOptions,
  type ScreenHeaderAction,
  type ScreenHeaderProps,
} from './organisms/screen-header';
export type {
  HeaderActionSpec,
  HeaderGroup,
  ScreenHeaderSpec,
} from './organisms/native-header/header-spec';
export type {
  HeaderMenuSpec,
  MenuActionNode,
  MenuConfirmNode,
  MenuNode,
  MenuSectionNode,
  MenuSubmenuNode,
  SfSymbolName,
} from './organisms/native-header/header-menu-spec';
export { validateMenuTree } from './organisms/native-header/header-menu-spec';
export { useHeaderHeightStore } from './core/lib/headerHeightStore';
export { DEFAULT_NATIVE_HEADERS, useNativeHeaderStore } from './core/lib/nativeHeaderStore';
export { useNativeHeaderPath } from './organisms/native-header/use-header-env';
export { useScrollUnder } from './organisms/native-header/use-scroll-under';
export { useNativeStackHeaderHeight } from './organisms/native-header/use-native-stack-header-height';
export { PageSheet, type PageSheetProps } from './organisms/page-sheet';
export { MenuPanel, MenuTouchCaptureContext, type MenuPanelProps } from './organisms/menu-panel';
export {
  KEYBOARD_TOOLBAR_Z,
  KeyboardToolbarAwareScrollView,
  KeyboardToolbarButton,
  KeyboardToolbarRail,
  KeyboardToolbarTarget,
  useKeyboardToolbarTarget,
  type KeyboardToolbarAwareScrollViewProps,
  type KeyboardToolbarButtonProps,
  type KeyboardToolbarRailProps,
  type KeyboardToolbarRenderContext,
  type KeyboardToolbarTargetProps,
  type UseKeyboardToolbarTargetOptions,
} from './organisms/keyboard-toolbar';
export { useKeyboardFrame, useKeyboardStore } from '@lib/keyboard';
export { useReducedMotion } from './core/lib/reducedMotion/useReducedMotion';
export type { KeyboardFrame } from '@lib/keyboard';
export { createOverlayRequestStore } from './core/lib/overlayRequestStore';
export {
  BarChart,
  type BarChartColor,
  type BarChartDatum,
  type BarChartProps,
} from './organisms/charts/BarChart';
export {
  LineChart,
  type LineChartColor,
  type LineChartDatum,
  type LineChartProps,
} from './organisms/charts/LineChart';
export {
  PieChart,
  type PieChartColor,
  type PieChartDatum,
  type PieChartProps,
} from './organisms/charts/PieChart';
export {
  StackedBarChart,
  type StackedBarChartBar,
  type StackedBarChartColor,
  type StackedBarChartProps,
  type StackedBarChartSegment,
} from './organisms/charts/StackedBarChart';
export {
  TimeSeriesChart,
  type TimeSeries,
  type TimeSeriesChartColor,
  type TimeSeriesChartProps,
  type TimeSeriesPoint,
  type TimeSeriesThreshold,
} from './organisms/charts/TimeSeriesChart';

export * from './core/theme';
export { CompactHeader, CompactIconButton, CompactSchemeProvider, CompactTabs, DenseActionRow, FloatingBar, FloatingSurface, SearchPill, compactColors, useCompactColors } from './organisms/compact-navigation';
export { SheetPager } from './organisms/sheet-pager';
export { MarqueeLabel } from './atoms/marquee-label';
