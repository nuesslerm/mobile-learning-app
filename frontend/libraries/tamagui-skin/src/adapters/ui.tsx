import { XStack, YStack, styled } from '@lib/tamagui-design-system/primitives';

import { tamaguiSkin as skin } from '../index';

// The skin's layout as styled() variants: a screen imports these statically, so Tamagui's compiler can flatten each box.
// The steps are the design system's space tokens 1 to 5; a number is points a screen computed (a safe-area inset).
const layout = {
  variants: {
    gap: { none: { gap: 0 }, xs: { gap: '1' }, sm: { gap: '2' }, md: { gap: '3' }, lg: { gap: '4' }, xl: { gap: '5' }, ':number': (value: number) => ({ gap: value }) },
    padding: { none: { p: 0 }, xs: { p: '1' }, sm: { p: '2' }, md: { p: '3' }, lg: { p: '4' }, xl: { p: '5' }, ':number': (value: number) => ({ p: value }) },
    paddingX: { none: { px: 0 }, xs: { px: '1' }, sm: { px: '2' }, md: { px: '3' }, lg: { px: '4' }, xl: { px: '5' }, ':number': (value: number) => ({ px: value }) },
    paddingY: { none: { py: 0 }, xs: { py: '1' }, sm: { py: '2' }, md: { py: '3' }, lg: { py: '4' }, xl: { py: '5' }, ':number': (value: number) => ({ py: value }) },
    paddingTop: { none: { pt: 0 }, xs: { pt: '1' }, sm: { pt: '2' }, md: { pt: '3' }, lg: { pt: '4' }, xl: { pt: '5' }, ':number': (value: number) => ({ pt: value }) },
    paddingBottom: { none: { pb: 0 }, xs: { pb: '1' }, sm: { pb: '2' }, md: { pb: '3' }, lg: { pb: '4' }, xl: { pb: '5' }, ':number': (value: number) => ({ pb: value }) },
    marginX: { none: { mx: 0 }, xs: { mx: '1' }, sm: { mx: '2' }, md: { mx: '3' }, lg: { mx: '4' }, xl: { mx: '5' }, ':number': (value: number) => ({ mx: value }) },
    marginTop: { none: { mt: 0 }, xs: { mt: '1' }, sm: { mt: '2' }, md: { mt: '3' }, lg: { mt: '4' }, xl: { mt: '5' }, ':number': (value: number) => ({ mt: value }) },
    marginBottom: { none: { mb: 0 }, xs: { mb: '1' }, sm: { mb: '2' }, md: { mb: '3' }, lg: { mb: '4' }, xl: { mb: '5' }, ':number': (value: number) => ({ mb: value }) },
    align: { start: { items: 'flex-start' }, center: { items: 'center' }, end: { items: 'flex-end' }, stretch: { items: 'stretch' } },
    // `fill` and `distribute`, not `grow` and `justify`: those two are shorthands of the design system, and a shorthand wins over a variant
    distribute: { start: { justify: 'flex-start' }, center: { justify: 'center' }, end: { justify: 'flex-end' }, between: { justify: 'space-between' } },
    fill: { true: { flex: 1 } },
    wrap: { true: { flexWrap: 'wrap' } },
    surface: { none: {}, base: { bg: 'background' }, group: { bg: 'color2' }, raised: { bg: 'color3' }, accent: { bg: 'blue9' }, onAccent: { bg: 'rgba(255,255,255,0.2)' }, done: { bg: 'green3' } },
    radius: { none: { rounded: 0 }, sm: { rounded: '2' }, md: { rounded: '4' }, lg: { rounded: '6' }, pill: { rounded: '10' } },
    bordered: { true: { borderWidth: 1, borderColor: 'border-color' } },
  },
} as const;

export const Row = styled(XStack, layout);
export const Stack = styled(YStack, layout);

// Every other entry, under the name a screen imports it by.
export const PairedDesktops = skin.PairedDesktops;
export const SourceControl = skin.SourceControl;
export const WorkspaceActions = skin.WorkspaceActions;
export const HostWorkspaceList = skin.HostWorkspaceList;
export const WorkspaceOptions = skin.WorkspaceOptions;
export const PairingScreen = skin.PairingScreen;
export const PairingCodeSheet = skin.PairingCodeSheet;
export const NewTabSheet = skin.NewTabSheet;
export const SessionTabsSheet = skin.SessionTabsSheet;
export const SessionHeader = skin.SessionHeader;
export const ChatMessageText = skin.ChatMessageText;
export const ChatMessageMeta = skin.ChatMessageMeta;
export const ChatToolActivity = skin.ChatToolActivity;
export const ChatSurface = skin.ChatSurface;
export const ChatImage = skin.ChatImage;
export const ChatImageViewer = skin.ChatImageViewer;
export const MessageBubble = skin.MessageBubble;
export const Composer = skin.Composer;
export const ComposerAddButton = skin.ComposerAddButton;
export const ComposerSuggestionList = skin.ComposerSuggestionList;
export const ComposerOptions = skin.ComposerOptions;
export const ComposerSendButton = skin.ComposerSendButton;
export const HomeSettingsGroup = skin.HomeSettingsGroup;
export const HomeSettingsScreen = skin.HomeSettingsScreen;
export const HomeSettingsNote = skin.HomeSettingsNote;
export const HomeSurface = skin.HomeSurface;
export const HomeTabBar = skin.HomeTabBar;
export const HomeTabHeader = skin.HomeTabHeader;
export const HomeEmptyState = skin.HomeEmptyState;
export const HomeAgentSection = skin.HomeAgentSection;
export const HomeSearchField = skin.HomeSearchField;
export const HomeActionSheet = skin.HomeActionSheet;
export const HomeSettingsRow = skin.HomeSettingsRow;
export const BrandMark = skin.BrandMark;
export const PairDesktopButton = skin.PairDesktopButton;
export const UnpairedHome = skin.UnpairedHome;
export const OnboardingChoice = skin.OnboardingChoice;
export const NotificationChoices = skin.NotificationChoices;
export const BottomSheet = skin.BottomSheet;
export const ChatSizeControl = skin.ChatSizeControl;
export const ChatSpacingControl = skin.ChatSpacingControl;
export const WorkspaceTabControl = skin.WorkspaceTabControl;
export const WorkspaceTabText = skin.WorkspaceTabText;
export const WorkspaceTabInput = skin.WorkspaceTabInput;
export const WorkspaceTabIcon = skin.WorkspaceTabIcon;
export const Icon = skin.Icon;
export const Text = skin.Text;
export const PlacedText = skin.PlacedText;
export const PlacedInput = skin.PlacedInput;
export const ProgressBar = skin.ProgressBar;
export const Button = skin.Button;
export const TextField = skin.TextField;
export const Switch = skin.Switch;
export const Spinner = skin.Spinner;
export const Notice = skin.Notice;
export const IconButton = skin.IconButton;
export const Badge = skin.Badge;
export const Chip = skin.Chip;
export const SegmentedControl = skin.SegmentedControl;
export const ToggleGroup = skin.ToggleGroup;
export const Tabs = skin.Tabs;
export const Separator = skin.Separator;
export const Textarea = skin.Textarea;
export const Card = skin.Card;
export const CardHeader = skin.CardHeader;
export const CardContent = skin.CardContent;
export const ListItem = skin.ListItem;
export const InsetGroup = skin.InsetGroup;
export const StatTile = skin.StatTile;
export const Admonition = skin.Admonition;
export const CodeBlock = skin.CodeBlock;
export const Markdown = skin.Markdown;
export const DiffView = skin.DiffView;
export const Sheet = skin.Sheet;
export const SheetScroll = skin.SheetScroll;
export const PageSheet = skin.PageSheet;
export const SheetPager = skin.SheetPager;
export const AlertDialog = skin.AlertDialog;
export const PromptDialog = skin.PromptDialog;
export const ContentDialog = skin.ContentDialog;
export const ScreenHeader = skin.ScreenHeader;
export const ScreenScroll = skin.ScreenScroll;
export const CollapsingHeader = skin.CollapsingHeader;
export const AppearanceSettings = skin.AppearanceSettings;
export const CompactHeader = skin.CompactHeader;
export const CompactIconButton = skin.CompactIconButton;
export const CompactTabs = skin.CompactTabs;
export const DenseActionRow = skin.DenseActionRow;
export const FloatingBar = skin.FloatingBar;
export const FloatingSurface = skin.FloatingSurface;
export const SearchPill = skin.SearchPill;
export const BarChart = skin.BarChart;
export const LineChart = skin.LineChart;
export const PieChart = skin.PieChart;
export const StackedBarChart = skin.StackedBarChart;
export const TimeSeriesChart = skin.TimeSeriesChart;
export const HomeSettingsSectionTitle = skin.HomeSettingsSectionTitle;
export const HomeSettingsSpacer = skin.HomeSettingsSpacer;
export const ChatTextPreview = skin.ChatTextPreview;
export const OptionSheet = skin.OptionSheet;
