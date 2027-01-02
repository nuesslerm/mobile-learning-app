import type { SourceControlProps } from './SourceControl';
import type { HostWorkspaceListProps, WorkspaceActionsProps } from './HostWorkspaceList';
import type { WorkspaceOptionsProps } from './WorkspaceOptions';
import type { PairingScreenProps, PairingCodeSheetProps } from './PairingComponents';
import type { ComponentType, ReactNode } from 'react';
import type { BottomSheetProps } from './BottomSheet';
import type { WorkspaceTabControlProps, WorkspaceTabIconProps, WorkspaceTabInputProps, WorkspaceTabTextProps } from './WorkspaceTabComponents';
import type { LayoutProps, PlacedInputProps, PlacedTextProps, ProgressBarProps, TextProps } from './Layout';
import type { IconProps } from './Icon';
import type {
  BadgeProps,
  ButtonProps,
  ChipProps,
  IconButtonProps,
  NoticeProps,
  RangePillsProps,
  SegmentedControlProps,
  SeparatorProps,
  SpinnerProps,
  SwitchProps,
  TabsProps,
  TextareaProps,
  TextFieldProps,
  ToggleGroupProps,
} from './Controls';
import type {
  AdmonitionProps,
  CardContentProps,
  CardHeaderProps,
  CardProps,
  CodeBlockProps,
  DiffViewProps,
  InsetGroupProps,
  ListItemProps,
  MarkdownProps,
  StatTileProps,
} from './Surfaces';
import type { MenuPanelProps, ScreenHeaderSpec } from './Menu';
import type { KeyboardToolbarButtonProps, KeyboardToolbarRailProps, KeyboardToolbarScrollProps, KeyboardToolbarTargetProps } from './KeyboardToolbar';
import type { AlertDialogProps, ContentDialogProps, PageSheetProps, PromptDialogProps, SheetHeaderProps, SheetPagerProps, SheetProps, SheetScrollProps } from './Overlays';
import type {
  CompactHeaderProps,
  CompactIconButtonProps,
  CollectionHeroProps,
  CompactTabsProps,
  DenseActionRowProps,
  FloatingBarProps,
  FloatingSurfaceProps,
  MarqueeLabelProps,
  TabDockProps,
  AppearanceSettingsProps,
  ScreenHeaderProps,
  ScreenScrollProps,
  SearchPillProps,
  CollapsingHeaderProps,
  GlassFillProps,
} from './Chrome';
import type { BarChartProps, LaneChartProps, LineChartProps, PieChartProps, SparklineProps, StackedBarChartProps, TimeSeriesChartProps } from './Charts';
import type { ComposerOptionsProps, NewTabSheetProps, SessionTabsSheetProps, SessionHeaderProps, ChatMessageTextProps, ChatMessageMetaProps, ChatToolActivityProps, ChatImageProps, ChatImageViewerProps, ComposerProps, ComposerAddButtonProps, ComposerSuggestionListProps, ComposerSendButtonProps, MessageBubbleProps } from './ChatComponents';

export interface OnboardingChoiceProps {
  label: string;
  accessibilityLabel?: string;
  primary?: boolean;
  busy: boolean;
  disabled: boolean;
  onPress: () => void;
}

export interface NotificationChoicesProps {
  enableLabel: string;
  enableAccessibilityLabel: string;
  skipLabel: string;
  skipAccessibilityLabel: string;
  busyChoice: 'enable' | 'skip' | null;
  disabled: boolean;
  onChoice: (choice: 'enable' | 'skip') => void;
}

export interface UnpairedHomeProps {
  contentMaxWidth: number;
  isWideLayout: boolean;
  bottomInset: number;
  title: string;
  description: string;
  steps: readonly { id: string; title: string; description: string }[];
  pairLabel: string;
  onPairDesktop: () => void;
}

export interface PairDesktopButtonProps {
  label: string;
  onPress: () => void;
}

/** The five tabs of the Orca home, in the order its bar shows them. */
export type HomeTabId = 'feed' | 'bots' | 'agents' | 'usage' | 'automations';

/**
 * The glyphs the home draws.
 *
 * The design system owns the ink and the drawing, so a host names the glyph it
 * wants instead of shipping one.
 */
export type HomeIconKind =
  | 'bots'
  | 'settings'
  | 'add'
  | 'search'
  | 'options'
  | 'back'
  | 'agents'
  | 'usage'
  | 'automations'
  | 'appearance'
  | 'terminal'
  | 'chatUi'
  | 'browser'
  | 'voice'
  | 'notifications'
  | 'troubleshooting'
  | 'about'
  | 'privacyPolicy'
  | 'support'
  | 'menu';

export interface HomeTabDescriptor {
  id: HomeTabId;
  /** The label under the glyph. */
  label: string;
  /** A count badge over the glyph; the bar draws it only above zero. */
  badge?: number;
}

export interface HomeTabBarProps {
  /** The tabs the bar shows, in the order it shows them. */
  tabs: readonly HomeTabDescriptor[];
  /** The tab the bar marks as selected. */
  active: HomeTabId;
  /** The device's bottom safe-area inset; the bar keeps a minimum padding under its row. */
  bottomInset: number;
  onSelect: (tab: HomeTabId) => void;
}

/** An icon action in a tab's header. */
export interface HomeTabHeaderAction {
  id: string;
  accessibilityLabel: string;
  /** The glyph the action draws. */
  icon: HomeIconKind;
  onPress: () => void;
  /** The surface the action opens is showing. */
  active?: boolean;
  disabled?: boolean;
}

export interface HomeTabHeaderProps {
  title: string;
  /** Set on a root screen under the drawer: draws the drawer button in the top left. */
  onMenu?: () => void;
  /** The header's icon actions; the original allows at most two. */
  actions?: readonly HomeTabHeaderAction[];
}

export interface HomeEmptyStateProps {
  /** The glyph that names the empty area. */
  icon: HomeIconKind;
  title: string;
  message?: string;
  /** The glyph's size; the original's empty states differ. */
  iconSize?: number;
  /** The glyph's stroke width; the original's agents robot draws lighter. */
  iconStrokeWidth?: number;
  /** The title's size; the original's empty states differ. */
  titleSize?: number;
  /** The body's size; the original's empty states differ. */
  bodySize?: number;
  /** The space between the glyph and the title. */
  iconGap?: number;
  /** The space between the title and the body. */
  titleGap?: number;
}

export interface HomeAgentSectionProps {
  title: string;
  rows: {id: string; title: string; place: string; age: string; unread: boolean; status: 'working' | 'waiting' | 'blocked' | 'done' | 'failed' | 'interrupted'}[];
  onSelect: (id: string) => void;
}

export interface HomeSearchFieldProps {
  value: string;
  onChangeText: (value: string) => void;
  placeholder: string;
  onClear: () => void;
}

/** A row of the home's options sheet. */
export interface HomeActionSheetAction {
  id: string;
  label: string;
  /** The row marks the choice it stands for. */
  checked?: boolean;
  disabled?: boolean;
  onPress: () => void;
}

export interface HomeActionSheetProps {
  visible: boolean;
  /** The sheet's rows, in the groups the original draws them in. */
  groups: readonly (readonly HomeActionSheetAction[])[];
  onClose: () => void;
  testID?: string;
}

export interface HomeSettingsRowProps {
  /** The glyph the row leads with; a row without one carries no icon slot. */
  icon?: HomeIconKind;
  label: string;
  /** The current value in grey, right of the label. */
  value?: string;
  /** The action the row offers on the right, e.g. "Update". */
  accessory?: string;
  /** The row opens another screen: it draws a chevron. */
  navigates?: boolean;
  /** The row is the picked option: it draws a check. */
  selected?: boolean;
  /** The row carries a switch; picking the row does not change it. */
  toggle?: {
    value: boolean;
    onValueChange: (value: boolean) => void;
    accessibilityLabel?: string;
  };
  disabled?: boolean;
  /** The row's accessible name; it defaults to the label, or the label and the value. */
  accessibilityLabel?: string;
  onPress?: () => void;
}

/**
 * Where a group's hairlines start, in points from the group's left edge.
 *
 * A group whose rows lead with an icon lines its hairlines up with the row
 * text: the row padding, the icon slot and the gap. A group without icons
 * starts them at the row padding.
 */
export const HOME_SETTINGS_SEPARATOR_INSET = 52;
export const HOME_SETTINGS_SEPARATOR_INSET_PLAIN = 16;

export interface HomeSettingsGroupProps {
  /** Where the group's hairlines start; it defaults to the icon group's inset. */
  separatorInset?: number;
  children: ReactNode;
}

/** A settings screen: the bar with its back button and title, then its rows. */
export interface HomeSettingsScreenProps {
  title: string;
  /** The safe area above the screen; the skin decides what sits in it. */
  topInset: number;
  onBack: () => void;
  onMenu?: () => void;
  children: ReactNode;
}

/** Grey text under a group: what the group means, or why it is empty. */
export interface HomeSettingsNoteProps {
  children: ReactNode;
}

/** A caption above a settings group, e.g. "TEXT". */
export interface HomeSettingsSectionTitleProps {
  children: string;
}

/** Room between two settings groups where a skin does not space them itself. */
export interface HomeSettingsSpacerProps {
  size?: 'md' | 'lg';
}

/** A sample exchange in the chat's current text settings. */
export interface ChatTextPreviewProps {
  question: string;
  activity: string;
  answer: string;
  copyCode?: (text: string) => Promise<boolean>;
}

/** A sheet that offers one choice out of a few. */
export interface OptionSheetProps {
  title: string;
  /** The accessible name of the way out without choosing. */
  dismissLabel: string;
  options: readonly { id: string; label: string; subtitle?: string; selected?: boolean }[];
  bottomInset: number;
  onSelect: (id: string) => void;
  onClose: () => void;
  testID?: string;
}

export interface PairedDesktopsProps {
  desktop?: { name: string; summary: string; offline?: boolean };
  onPair: () => void;
  onOpen: () => void;
}

export interface Skin {
  PairedDesktops: ComponentType<PairedDesktopsProps>;
  SourceControl: ComponentType<SourceControlProps>;
  WorkspaceActions: ComponentType<WorkspaceActionsProps>;
  HostWorkspaceList: ComponentType<HostWorkspaceListProps>;
  WorkspaceOptions: ComponentType<WorkspaceOptionsProps>;
  PairingScreen: ComponentType<PairingScreenProps>;
  PairingCodeSheet: ComponentType<PairingCodeSheetProps>;
  NewTabSheet: ComponentType<NewTabSheetProps>;
  SessionTabsSheet: ComponentType<SessionTabsSheetProps>;
  SessionHeader: ComponentType<SessionHeaderProps>;
  ChatMessageText: ComponentType<ChatMessageTextProps>;
  ChatMessageMeta: ComponentType<ChatMessageMetaProps>;
  ChatToolActivity: ComponentType<ChatToolActivityProps>;
  ChatSurface: ComponentType<{ children: ReactNode }>;
  ChatImage: ComponentType<ChatImageProps>;
  ChatImageViewer: ComponentType<ChatImageViewerProps>;
  MessageBubble: ComponentType<MessageBubbleProps>;
  Composer: ComponentType<ComposerProps>;
  ComposerAddButton: ComponentType<ComposerAddButtonProps>;
  ComposerSuggestionList: ComponentType<ComposerSuggestionListProps>;
  ComposerOptions: ComponentType<ComposerOptionsProps>;
  ComposerSendButton: ComponentType<ComposerSendButtonProps>;
  HomeSettingsGroup: ComponentType<HomeSettingsGroupProps>;
  HomeSettingsScreen: ComponentType<HomeSettingsScreenProps>;
  HomeSettingsNote: ComponentType<HomeSettingsNoteProps>;
  HomeSurface: ComponentType<{ children: ReactNode }>;
  HomeTabBar: ComponentType<HomeTabBarProps>;
  HomeTabHeader: ComponentType<HomeTabHeaderProps>;
  HomeEmptyState: ComponentType<HomeEmptyStateProps>;
  HomeAgentSection: ComponentType<HomeAgentSectionProps>;
  HomeSearchField: ComponentType<HomeSearchFieldProps>;
  HomeActionSheet: ComponentType<HomeActionSheetProps>;
  HomeSettingsRow: ComponentType<HomeSettingsRowProps>;
  BrandMark: ComponentType<{ size?: number }>;
  PairDesktopButton: ComponentType<PairDesktopButtonProps>;
  UnpairedHome: ComponentType<UnpairedHomeProps>;
  OnboardingChoice: ComponentType<OnboardingChoiceProps>;
  NotificationChoices: ComponentType<NotificationChoicesProps>;
  BottomSheet: ComponentType<BottomSheetProps>;
  ChatSizeControl: ComponentType<{ label: string }>;
  ChatSpacingControl: ComponentType<{ label?: boolean }>;
  WorkspaceTabControl: ComponentType<WorkspaceTabControlProps>;
  WorkspaceTabText: ComponentType<WorkspaceTabTextProps>;
  WorkspaceTabInput: ComponentType<WorkspaceTabInputProps>;
  WorkspaceTabIcon: ComponentType<WorkspaceTabIconProps>;
  Icon: ComponentType<IconProps>;
  /** Lays its children out side by side. */
  Row: ComponentType<LayoutProps>;
  /** Lays its children out one under the other. */
  Stack: ComponentType<LayoutProps>;
  Text: ComponentType<TextProps>;
  PlacedText: ComponentType<PlacedTextProps>;
  PlacedInput: ComponentType<PlacedInputProps>;
  ProgressBar: ComponentType<ProgressBarProps>;
  Button: ComponentType<ButtonProps>;
  TextField: ComponentType<TextFieldProps>;
  Switch: ComponentType<SwitchProps>;
  Spinner: ComponentType<SpinnerProps>;
  Notice: ComponentType<NoticeProps>;
  IconButton: ComponentType<IconButtonProps>;
  Badge: ComponentType<BadgeProps>;
  Chip: ComponentType<ChipProps>;
  SegmentedControl: ComponentType<SegmentedControlProps>;
  ToggleGroup: ComponentType<ToggleGroupProps>;
  Tabs: ComponentType<TabsProps>;
  RangePills: ComponentType<RangePillsProps>;
  Separator: ComponentType<SeparatorProps>;
  Textarea: ComponentType<TextareaProps>;
  Card: ComponentType<CardProps>;
  CardHeader: ComponentType<CardHeaderProps>;
  CardContent: ComponentType<CardContentProps>;
  ListItem: ComponentType<ListItemProps>;
  InsetGroup: ComponentType<InsetGroupProps>;
  StatTile: ComponentType<StatTileProps>;
  Admonition: ComponentType<AdmonitionProps>;
  CodeBlock: ComponentType<CodeBlockProps>;
  Markdown: ComponentType<MarkdownProps>;
  DiffView: ComponentType<DiffViewProps>;
  Sheet: ComponentType<SheetProps>;
  SheetScroll: ComponentType<SheetScrollProps>;
  SheetHeader: ComponentType<SheetHeaderProps>;
  KeyboardToolbarRail: ComponentType<KeyboardToolbarRailProps>;
  KeyboardToolbarButton: ComponentType<KeyboardToolbarButtonProps>;
  KeyboardToolbarTarget: ComponentType<KeyboardToolbarTargetProps>;
  KeyboardToolbarScroll: ComponentType<KeyboardToolbarScrollProps>;
  PageSheet: ComponentType<PageSheetProps>;
  SheetPager: ComponentType<SheetPagerProps>;
  AlertDialog: ComponentType<AlertDialogProps>;
  PromptDialog: ComponentType<PromptDialogProps>;
  ContentDialog: ComponentType<ContentDialogProps>;
  ScreenHeader: ComponentType<ScreenHeaderProps>;
  ScreenScroll: ComponentType<ScreenScrollProps>;
  CollapsingHeader: ComponentType<CollapsingHeaderProps>;
  GlassFill: ComponentType<GlassFillProps>;
  AppearanceSettings: ComponentType<AppearanceSettingsProps>;
  CompactHeader: ComponentType<CompactHeaderProps>;
  CompactIconButton: ComponentType<CompactIconButtonProps>;
  CompactTabs: ComponentType<CompactTabsProps>;
  DenseActionRow: ComponentType<DenseActionRowProps>;
  FloatingBar: ComponentType<FloatingBarProps>;
  FloatingSurface: ComponentType<FloatingSurfaceProps>;
  MarqueeLabel: ComponentType<MarqueeLabelProps>;
  TabDock: ComponentType<TabDockProps>;
  CollectionHero: ComponentType<CollectionHeroProps>;
  MenuPanel: ComponentType<MenuPanelProps>;
  /** A top bar with menus, from one description. */
  MenuScreenHeader: ComponentType<ScreenHeaderSpec>;
  SearchPill: ComponentType<SearchPillProps>;
  BarChart: ComponentType<BarChartProps>;
  LineChart: ComponentType<LineChartProps>;
  Sparkline: ComponentType<SparklineProps>;
  LaneChart: ComponentType<LaneChartProps>;
  PieChart: ComponentType<PieChartProps>;
  StackedBarChart: ComponentType<StackedBarChartProps>;
  TimeSeriesChart: ComponentType<TimeSeriesChartProps>;
  HomeSettingsSectionTitle: ComponentType<HomeSettingsSectionTitleProps>;
  HomeSettingsSpacer: ComponentType<HomeSettingsSpacerProps>;
  ChatTextPreview: ComponentType<ChatTextPreviewProps>;
  OptionSheet: ComponentType<OptionSheetProps>;
}
