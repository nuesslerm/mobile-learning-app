import type { BoxProps } from '@lib/skin/ui';

import { orcaSkin as skin } from '../index';

import { Row as SkinRow, Stack as SkinStack } from './layout/layout';

// What a screen imports statically in a build made for this skin: the same boxes the skin object carries, under the static names.
export function Row({ fill, distribute, ...rest }: BoxProps) {
  return <SkinRow {...rest} grow={fill} justify={distribute} />;
}

export function Stack({ fill, distribute, ...rest }: BoxProps) {
  return <SkinStack {...rest} grow={fill} justify={distribute} />;
}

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
