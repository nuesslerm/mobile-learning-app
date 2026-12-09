// Public API of the Tamagui design system.
//
// What is NOT here, and why: no `cn`, because there are no class strings to
// merge; no `DebugOverlayNode`, because that exists to serve app #1's
// testID-inventory tooling which this app is exempt from; no depth/3D
// exports, because that grammar is the thing being replaced.

export { View, type ViewProps } from './ui/ui/view';
export { Text, type TextProps } from './ui/ui/text';
export { Icon, type IconProps } from './ui/ui/icon';
export { Separator, type SeparatorProps } from './ui/ui/separator';
export { Spinner, type SpinnerProps } from './ui/ui/spinner';
export { Button, type ButtonProps, type ButtonVariant } from './ui/ui/button';
export { IconButton, type IconButtonProps } from './ui/ui/icon-button';
export { Badge, type BadgeProps } from './ui/ui/badge';
export {
  Card,
  CardContent,
  CardHeader,
  type CardContentProps,
  type CardHeaderProps,
  type CardProps,
} from './ui/ui/card';
export { Chip, type ChipProps } from './ui/ui/chip';
export { CodeBlock, type CodeBlockProps } from './ui/ui/code-block';
export { ListItem, type ListItemProps } from './ui/ui/list-item';
export {
  SegmentedControl,
  type SegmentedControlProps,
} from './ui/ui/segmented-control';
export { Switch, type SwitchProps } from './ui/ui/switch';
export { UnderlineTabs, type UnderlineTabsProps } from './ui/ui/underline-tabs';
export { RangePills, type RangePillsProps } from './ui/ui/range-pills';
export {
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
  type TabsContentProps,
  type TabsListProps,
  type TabsProps,
  type TabsTriggerProps,
} from './ui/ui/Tabs';
export {
  ToggleGroup,
  ToggleGroupItem,
  type ToggleGroupItemProps,
  type ToggleGroupProps,
} from './ui/ui/ToggleGroup';
export { Textarea, type TextareaProps } from './ui/ui/Textarea';
export { TextField, type TextFieldProps, BareInput, Input, Label } from './ui/ui/text-field';
export {
  Admonition,
  type AdmonitionProps,
  type AdmonitionVariant,
} from './ui/ui/Admonition';
export { StatTile, type StatTileProps } from './ui/ui/StatTile';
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
} from './ui/ui/alert-dialog';
export { PromptDialog, type PromptDialogProps } from './ui/ui/prompt-dialog';
export { useOpenSheetStore } from './core/lib/openSheetStore';
export { InsetGroup, type InsetGroupProps } from './ui/composites/inset-group';
export {
  ComposerBase,
  useAutoGrowInput,
  type ComposerBaseProps,
} from './ui/composites/composer-base';
export { Markdown, type MarkdownProps } from './ui/composites/markdown';
export {
  DiffView,
  type DiffViewProps,
  type ParsedDiffFile,
  type ParsedDiffHunk,
  type ParsedDiffLine,
} from './ui/composites/diff-view';
export {
  ScreenHeader,
  useScreenHeaderOptions,
  type ScreenHeaderAction,
  type ScreenHeaderProps,
} from './ui/composites/screen-header';
export type {
  HeaderActionSpec,
  HeaderGroup,
  ScreenHeaderSpec,
} from './ui/composites/native-header/header-spec';
export type {
  HeaderMenuSpec,
  MenuActionNode,
  MenuConfirmNode,
  MenuNode,
  MenuSectionNode,
  MenuSubmenuNode,
  SfSymbolName,
} from './ui/composites/native-header/header-menu-spec';
export { validateMenuTree } from './ui/composites/native-header/header-menu-spec';
export { useHeaderHeightStore } from './core/lib/headerHeightStore';
export { DEFAULT_NATIVE_HEADERS, useNativeHeaderStore } from './core/lib/nativeHeaderStore';
export { useNativeHeaderPath } from './ui/composites/native-header/use-header-env';
export { useScrollUnder } from './ui/composites/native-header/use-scroll-under';
export { useNativeStackHeaderHeight } from './ui/composites/native-header/use-native-stack-header-height';
export { PageSheet, type PageSheetProps } from './ui/ui/page-sheet';
export { MenuPanel, MenuTouchCaptureContext, type MenuPanelProps } from './ui/composites/menu-panel';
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
} from './ui/composites/keyboard-toolbar';
export { useKeyboardFrame, useKeyboardStore } from '@lib/keyboard';
export { useReducedMotion } from './core/lib/reducedMotion/useReducedMotion';
export type { KeyboardFrame } from '@lib/keyboard';
export { createOverlayRequestStore } from './core/lib/overlayRequestStore';
export {
  BarChart,
  type BarChartColor,
  type BarChartDatum,
  type BarChartProps,
} from './ui/ui/charts/BarChart';
export {
  LineChart,
  type LineChartColor,
  type LineChartDatum,
  type LineChartProps,
} from './ui/ui/charts/LineChart';
export {
  PieChart,
  type PieChartColor,
  type PieChartDatum,
  type PieChartProps,
} from './ui/ui/charts/PieChart';
export {
  StackedBarChart,
  type StackedBarChartBar,
  type StackedBarChartColor,
  type StackedBarChartProps,
  type StackedBarChartSegment,
} from './ui/ui/charts/StackedBarChart';
export {
  TimeSeriesChart,
  type TimeSeries,
  type TimeSeriesChartColor,
  type TimeSeriesChartProps,
  type TimeSeriesPoint,
  type TimeSeriesThreshold,
} from './ui/ui/charts/TimeSeriesChart';

export * from './core/theme';
export { CompactHeader, CompactIconButton, CompactSchemeProvider, CompactTabs, DenseActionRow, FloatingBar, FloatingSurface, SearchPill, compactColors, useCompactColors } from './ui/composites/compact-navigation';
export { SheetPager } from './ui/composites/sheet-pager';
export { MarqueeLabel } from './ui/composites/marquee-label';
