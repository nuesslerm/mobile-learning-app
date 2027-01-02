import type { ShowcaseItem } from '../catalog';

import {
  BadgeItem,
  ButtonItem,
  IconButtonItem,
  IconItem,
  SeparatorItem,
  SpinnerItem,
  TextItem,
} from './basics';
import { BADGE_STATES, BUTTON_STATES, ICON_BUTTON_STATES, RowItem, SEPARATOR_STATES, SPINNER_STATES, StackItem, TEXT_STATES } from './basicStates';
import { ColorsItem } from './colors';
import {
  CodeBlockItem,
  ComposerItem,
  DiffViewItem,
  MarkdownItem,
} from './codingAgent';
import {
  ChatMessageMetaItem,
  ChatMessageTextItem,
  COMPOSER_STATES,
  ComposerAddButtonItem,
  ComposerSendButtonItem,
  MessageBubbleItem,
  SessionHeaderItem,
} from './chatStates';
import { BarChartItem, LaneChartItem, LineChartItem, RangePillsItem, SparklineItem, TabsItem } from './charts';
import { CompactNavigationItem } from './compactNavigation';
import { GlassPickerItem } from './glassPicker';
import { MASCOT_POSE_ITEMS, MascotLineupItem } from './mascots';
import {
  ChipItem,
  SegmentedControlItem,
  SwitchItem,
  TextFieldItem,
} from './inputs';
import { CHIP_STATES, RANGE_PILLS_STATES, SEGMENTED_CONTROL_STATES, SWITCH_STATES, TABS_STATES, TEXT_FIELD_STATES } from './inputStates';
import { DrawerItem } from './navigation';
import {
  CollectionHeroItem,
  CompactHeaderItem,
  CompactIconButtonItem,
  DenseActionRowItem,
  FloatingBarItem,
  FloatingSurfaceItem,
  ICON_STATES,
  MarqueeLabelItem,
  MenuPanelItem,
  PlacedTextItem,
  SearchPillItem,
  TabDockItem,
} from './pilotStates';
import { AlertDialogItem, PromptDialogItem } from './overlays';
import { ALERT_DIALOG_STATES, CompactTabsItem, PROMPT_DIALOG_STATES, SHEET_STATES, SheetHeaderItem, SheetPagerItem, SheetScrollItem } from './overlayStates';
import { BottomSheetItem, ContentDialogItem, OptionSheetItem, PageSheetItem } from './sheetStates';
import { SheetExamples } from './sheets';
import { CardItem, ListItemsItem, StatTileItem } from './surfaces';
import { BAR_CHART_STATES, LANE_CHART_STATES, LINE_CHART_STATES, PieChartItem, SPARKLINE_STATES, StackedBarChartItem, TimeSeriesChartItem } from './chartStates';
import { KeyboardToolbarButtonItem, KeyboardToolbarRailItem, KeyboardToolbarScrollItem, KeyboardToolbarTargetItem } from './keyboardStates';
import { CODE_BLOCK_STATES, DIFF_VIEW_STATES, MARKDOWN_STATES } from './codeStates';
import { CollapsingHeaderItem, GlassFillItem, MenuScreenHeaderItem, ScreenHeaderItem, ScreenScrollItem } from './chromeStates';
import { AdmonitionItem, CardContentItem, CardHeaderItem, NoticeItem, PlacedInputItem, ProgressBarItem, TextareaItem, ToggleGroupItem } from './formStates';
import { CARD_STATES, InsetGroupItem, ListItemItem, STAT_TILE_STATES } from './surfaceStates';
import { ChatToolActivityItem, ChatSurfaceItem, ChatImageItem, ChatImageViewerItem, ChatTextPreviewItem, ChatSizeControlItem, ChatSpacingControlItem, ComposerSuggestionListItem, ComposerOptionsItem } from './conversationStates';
import { HostWorkspaceListItem, SourceControlItem, WorkspaceActionsItem, WorkspaceOptionsItem, NewTabSheetItem, SessionTabsSheetItem, WorkspaceTabControlItem, WorkspaceTabTextItem, WorkspaceTabInputItem, WorkspaceTabIconItem } from './workspaceStates';
import { HomeTabHeaderItem, HomeTabBarItem, HomeEmptyStateItem, HomeAgentSectionItem, HomeSearchFieldItem, HomeSurfaceItem, HomeActionSheetItem } from './homeStates';
import { HomeSettingsRowItem, HomeSettingsGroupItem, HomeSettingsNoteItem, HomeSettingsSectionTitleItem, HomeSettingsSpacerItem, HomeSettingsScreenItem, AppearanceSettingsItem } from './settingsStates';
import { PairedDesktopsItem, PairingScreenItem, PairingCodeSheetItem, PairDesktopButtonItem, UnpairedHomeItem, OnboardingChoiceItem, NotificationChoicesItem, BrandMarkItem } from './pairingStates';

export const SHOWCASE_ITEMS: ShowcaseItem[] = [
  ColorsItem,
  { id: 'text', group: 'basics', title: 'Text', Component: TextItem, states: TEXT_STATES },
  { id: 'badge', group: 'basics', title: 'Badge', Component: BadgeItem, states: BADGE_STATES },
  { id: 'button', group: 'basics', title: 'Button', Component: ButtonItem, states: BUTTON_STATES },
  { id: 'icon-button', group: 'basics', title: 'IconButton', Component: IconButtonItem, states: ICON_BUTTON_STATES },
  { id: 'icon', group: 'basics', title: 'Icon', Component: IconItem, states: ICON_STATES },
  PlacedTextItem,
  { id: 'separator', group: 'basics', title: 'Separator', Component: SeparatorItem, states: SEPARATOR_STATES },
  { id: 'spinner', group: 'basics', title: 'Spinner', Component: SpinnerItem, states: SPINNER_STATES },
  RowItem,
  StackItem,
  { id: 'text-field', group: 'inputs', title: 'TextField', Component: TextFieldItem, states: TEXT_FIELD_STATES },
  { id: 'switch', group: 'inputs', title: 'Switch', Component: SwitchItem, states: SWITCH_STATES },
  { id: 'segmented-control', group: 'inputs', title: 'SegmentedControl', Component: SegmentedControlItem, states: SEGMENTED_CONTROL_STATES },
  { id: 'chip', group: 'inputs', title: 'Chip', Component: ChipItem, states: CHIP_STATES },
  { id: 'range-pills', group: 'inputs', title: 'RangePills', Component: RangePillsItem, states: RANGE_PILLS_STATES },
  PlacedInputItem,
  TextareaItem,
  ToggleGroupItem,
  { id: 'card', group: 'surfaces', title: 'Card', Component: CardItem, states: CARD_STATES },
  { id: 'list', group: 'surfaces', title: 'Lists', Component: ListItemsItem },
  ListItemItem,
  InsetGroupItem,
  { id: 'stat-tile', group: 'surfaces', title: 'StatTile', Component: StatTileItem, states: STAT_TILE_STATES },
  CardHeaderItem,
  CardContentItem,
  ProgressBarItem,
  NoticeItem,
  AdmonitionItem,
  { id: 'alert-dialog', group: 'overlays', title: 'AlertDialog', specimen: 'page', Component: AlertDialogItem, states: ALERT_DIALOG_STATES },
  { id: 'prompt-dialog', group: 'overlays', title: 'PromptDialog', specimen: 'page', Component: PromptDialogItem, states: PROMPT_DIALOG_STATES },
  { id: 'sheet', group: 'overlays', title: 'Sheet', frame: 'screen', specimen: 'page', Component: SheetExamples, states: SHEET_STATES },
  SheetHeaderItem,
  SheetScrollItem,
  SheetPagerItem,
  BottomSheetItem,
  PageSheetItem,
  ContentDialogItem,
  OptionSheetItem,
  { id: 'glass-picker', group: 'overlays', title: 'Glass approval picker', Component: GlassPickerItem },
  { id: 'compact-navigation', group: 'navigation', title: 'Compact navigation', frame: 'screen', Component: CompactNavigationItem },
  CompactTabsItem,
  CompactHeaderItem,
  CompactIconButtonItem,
  DenseActionRowItem,
  FloatingSurfaceItem,
  FloatingBarItem,
  SearchPillItem,
  MarqueeLabelItem,
  MenuPanelItem,
  TabDockItem,
  CollectionHeroItem,
  ScreenHeaderItem,
  MenuScreenHeaderItem,
  ScreenScrollItem,
  CollapsingHeaderItem,
  GlassFillItem,
  KeyboardToolbarButtonItem,
  KeyboardToolbarRailItem,
  KeyboardToolbarTargetItem,
  KeyboardToolbarScrollItem,
  { id: 'drawer', group: 'navigation', title: 'Navigation drawer', Component: DrawerItem },
  { id: 'tabs', group: 'navigation', title: 'Tabs', Component: TabsItem, states: TABS_STATES },
  { id: 'line-chart', group: 'charts', title: 'LineChart', Component: LineChartItem, states: LINE_CHART_STATES },
  { id: 'bar-chart', group: 'charts', title: 'BarChart', Component: BarChartItem, states: BAR_CHART_STATES },
  { id: 'sparkline', group: 'charts', title: 'Sparkline', Component: SparklineItem, states: SPARKLINE_STATES },
  { id: 'lane-chart', group: 'charts', title: 'LaneChart', Component: LaneChartItem, states: LANE_CHART_STATES },
  PieChartItem,
  StackedBarChartItem,
  TimeSeriesChartItem,
  { id: 'code-block', group: 'coding-agent', title: 'CodeBlock', Component: CodeBlockItem, states: CODE_BLOCK_STATES },
  { id: 'markdown', group: 'coding-agent', title: 'Markdown', Component: MarkdownItem, states: MARKDOWN_STATES },
  { id: 'diff-view', group: 'coding-agent', title: 'DiffView', Component: DiffViewItem, states: DIFF_VIEW_STATES },
  { id: 'composer', group: 'coding-agent', title: 'Composer', Component: ComposerItem, states: COMPOSER_STATES },
  ComposerAddButtonItem,
  ComposerSendButtonItem,
  SessionHeaderItem,
  MessageBubbleItem,
  ChatMessageTextItem,
  ChatMessageMetaItem,
  ChatToolActivityItem,
  ChatSurfaceItem,
  ChatImageItem,
  ChatImageViewerItem,
  ChatTextPreviewItem,
  ChatSizeControlItem,
  ChatSpacingControlItem,
  ComposerSuggestionListItem,
  ComposerOptionsItem,
  HostWorkspaceListItem,
  SourceControlItem,
  WorkspaceActionsItem,
  WorkspaceOptionsItem,
  NewTabSheetItem,
  SessionTabsSheetItem,
  WorkspaceTabControlItem,
  WorkspaceTabTextItem,
  WorkspaceTabInputItem,
  WorkspaceTabIconItem,
  HomeTabHeaderItem,
  HomeTabBarItem,
  HomeEmptyStateItem,
  HomeAgentSectionItem,
  HomeSearchFieldItem,
  HomeSurfaceItem,
  HomeActionSheetItem,
  HomeSettingsRowItem,
  HomeSettingsGroupItem,
  HomeSettingsNoteItem,
  HomeSettingsSectionTitleItem,
  HomeSettingsSpacerItem,
  HomeSettingsScreenItem,
  AppearanceSettingsItem,
  PairedDesktopsItem,
  PairingScreenItem,
  PairingCodeSheetItem,
  PairDesktopButtonItem,
  UnpairedHomeItem,
  OnboardingChoiceItem,
  NotificationChoicesItem,
  BrandMarkItem,
  { id: 'mascots', group: 'mascots', title: 'All mascots', Component: MascotLineupItem },
  ...MASCOT_POSE_ITEMS.map((item) => ({ ...item, group: 'mascots' as const })),
];
