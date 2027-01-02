export type {
  Skin,
  PairedDesktopsProps,
  PairDesktopButtonProps,
  UnpairedHomeProps,
  NotificationChoicesProps,
  OnboardingChoiceProps,
  HomeTabId,
  HomeTabDescriptor,
  HomeTabBarProps,
  HomeIconKind,
  HomeTabHeaderAction,
  HomeTabHeaderProps,
  HomeEmptyStateProps,
  HomeSearchFieldProps, HomeAgentSectionProps,
  HomeActionSheetAction,
  HomeActionSheetProps,
  HomeSettingsRowProps,
  HomeSettingsGroupProps,
  HomeSettingsScreenProps,
  HomeSettingsNoteProps,
  HomeSettingsSectionTitleProps,
  HomeSettingsSpacerProps,
  ChatTextPreviewProps,
  OptionSheetProps,
} from './ports/Skin';
export {
  HOME_SETTINGS_SEPARATOR_INSET,
  HOME_SETTINGS_SEPARATOR_INSET_PLAIN,
} from './ports/Skin';
export {
  SkinProvider,
  useSkin,
} from './core/SkinContext';
export { ROOT_MARKER, markRoot, markRoots } from './core/rootMarker';
export { TabDock } from './core/tabDock';
export { parseMarkdownBlocks, type MarkdownBlock } from './core/markdownBlocks';
export { CollectionHero } from './core/collectionHero';

export type { ChatTextPreference, ChatToolActivityProps, ChatImageProps, ChatImageViewerProps, ComposerSuggestion, ComposerSuggestions, ComposerProps, ComposerAddButtonProps, ComposerSuggestionListProps, ComposerSendButtonProps, MessageBubbleProps } from './ports/ChatComponents';
export type { PairingScreenProps, PairingCodeSheetProps } from './ports/PairingComponents';
export type { ComposerOptionsProps, ChatMessageTextProps, ChatMessageMetaProps, SessionHeaderProps, NewTabSheetProps, SessionTabsSheetProps } from './ports/ChatComponents';

export type { WorkspaceOptionGroup, WorkspaceOptionRow, WorkspaceOptionsProps } from './ports/WorkspaceOptions';

export type { HostWorkspaceListProps, WorkspaceActionsProps } from './ports/HostWorkspaceList';

export type { SourceControlProps, SourceCommit, SourceFile, SourceCodeLine, SourceFileReview } from './ports/SourceControl';

export type { SkinTheme, SkinColors, SkinCompactColors, SkinSyntaxColors, SkinTabColors } from './ports/SkinTheme';
export { SkinThemeProvider, useSkinTheme } from './core/SkinThemeContext';
export { isActionNode, validateMenuTree } from './core/menuTree';
export { SheetPresenceProvider, useAnnounceSheet, useAnySheetOpen, type SheetPresence } from './core/sheetPresence';
export type { AppearancePreference, AppearancePreferenceValue } from './core/appearance';
export { AppearancePreferenceContextProvider, useAppearancePreference, useHydratedColorScheme } from './core/appearance';
export { dockBottomPadding, dockScrollPaddingBottom } from './adapters/dockInsets';
export { computeDockBottomPadding, computeDockScrollPaddingBottom } from './core/dockInset';
export { ChatTextContext, useChatText } from './core/chatText';
export type { BottomSheetProps } from './ports/BottomSheet';
export type {
  WorkspaceTabControlProps,
  WorkspaceTabIconProps,
  WorkspaceTabInputHandle,
  WorkspaceTabInputProps,
  WorkspaceTabTextProps,
} from './ports/WorkspaceTabComponents';
export { ActiveSkinThemeProvider, SkinThemeBoundary } from './core/skinPreference';
export { BRAND_MARK } from './core/brandMark';
export { PanZoomImage } from './core/image/PanZoomImage';
export { IMAGE_ACTIONS, useImageActions, type ImageAction } from './core/imageActions';
export { useComposerOptions } from './core/composerOptions';
export { useHeldTouchGuard, useWorkspaceRename } from './core/workspaceActions';
export { commitAge, fileReviewHeading, fileStatusLetter, fileTotals, foldedRows, pullRequestFacts, changedFilesLabel, commitsLabel, sourceControlHeading, sourceControlLists, useLinkPullRequest } from './core/sourceControl';
export type { FoldedRow, SourcePullRequest } from './core/sourceControl';
export { fileName, sessionStatus, tabCountLabel, useFilePreview, useFileTree, useSessionMenu, useTabStrip } from './core/sessionHeader';
export type { FileTreeRow, SessionFileEntry, SessionFileSource, SessionMenuPage } from './core/sessionHeader';
export { ADD_CHOICES, fileToken, suggestionTrigger, useComposerEditing, useComposerSuggestionRows } from './core/composer';
export { GALLERY_ENTRIES, GALLERY_SECTIONS, SkinGallery } from './core/gallery';
export type { GallerySection } from './core/gallery';
export type { ShowcaseGroupId, ShowcaseItem, ShowcaseState } from './core/showcase/catalog';
export { SHOWCASE_CATALOG, SHOWCASE_GROUPS } from './core/showcase/catalog';
export { SHOWCASE_ITEMS } from './core/showcase/items';
export type { IsolatedShowcaseStateProps } from './core/showcase/IsolatedShowcaseState';
export { IsolatedShowcaseState } from './core/showcase/IsolatedShowcaseState';
export { ScreenFrame } from './core/showcase/ScreenFrame';
export { ShowcaseSheetBody, ShowcaseSheetRows } from './core/showcase/items/sheets';
export type { SkinShowcaseProps } from './core/showcase/SkinShowcase';
export { SkinShowcase } from './core/showcase/SkinShowcase';
export type { LayoutProps, PlacedInputProps, PlacedTextProps, ProgressBarProps, Space, Surface, TextProps } from './ports/Layout';
export { ICON_NAMES } from './ports/Icon';
export type { IconName, IconProps } from './ports/Icon';
export type {
  BadgeProps,
  ButtonLook,
  ButtonProps,
  ChipProps,
  Choice,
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
} from './ports/Controls';
export type {
  AdmonitionProps,
  CardContentProps,
  CardHeaderProps,
  CardProps,
  CodeBlockProps,
  DiffFile,
  DiffHunk,
  DiffLine,
  DiffViewProps,
  InsetGroupProps,
  ListItemProps,
  MarkdownProps,
  StatTileProps,
} from './ports/Surfaces';
export type {
  HeaderActionSpec,
  HeaderGroupItem,
  HeaderMenuSpec,
  HeaderStatusSpec,
  MenuActionNode,
  MenuConfirmNode,
  MenuNode,
  MenuPanelProps,
  MenuSectionNode,
  MenuSubmenuNode,
  ScreenHeaderSpec,
} from './ports/Menu';
export type { KeyboardToolbarButtonProps, KeyboardToolbarRailProps, KeyboardToolbarRenderContext, KeyboardToolbarScrollProps, KeyboardToolbarTargetProps } from './ports/KeyboardToolbar';
export type { AlertDialogProps, ContentDialogProps, PageSheetProps, PromptDialogProps, SheetAppearance, SheetHeaderProps, SheetPagerProps, SheetProps, SheetScrollProps } from './ports/Overlays';
export type {
  CompactHeaderProps,
  CompactIconButtonProps,
  CompactTabsProps,
  DenseActionRowProps,
  FloatingBarProps,
  FloatingSurfaceProps,
  AppearanceSettingsProps,
  ScreenHeaderAction,
  ScreenHeaderProps,
  ScreenScrollProps,
  SearchPillProps,
  CollapsingHeaderProps,
  GlassFillProps,
  MarqueeLabelProps,
  TabDockItem,
  TabDockProps,
  CollectionHeroProps,
} from './ports/Chrome';
export type { BarChartProps, ChartBand, ChartColor, ChartHeader, ChartRule, Lane, LaneChartProps, LaneSegment, LineChartProps, PieChartProps, SparklineProps, StackedBar, StackedBarChartProps, StackedBarSegment, TimeSeriesChartProps } from './ports/Charts';
export { axisScale, nearestIndex, chartSummary, type AxisScale } from './core/charts/geometry';
export { BREAKPOINTS, breakpointOf, type Breakpoint } from './core/breakpoints';
export { useBreakpoint } from './core/breakpoint';
export type { BoxProps } from './ports/layoutUi';
export type { SkinId } from './core/skinSelection';
export {
  ALL_SKINS,
  DESIGN_LABELS,
  availableSkinsForBuild,
  defaultSkinForEnv,
  getBootSkin,
  registerSkinSwitchHandler,
  resetSkinSelection,
  setBootSkin,
  subscribeSkinSelection,
  switchAppSkin,
  useSkinSelection,
} from './core/skinSelection';
export { KeyboardAvoidingSurface, nativePullToRefresh } from './adapters/nativeControls';
export { useCopyFeedback } from './core/copyFeedback';
