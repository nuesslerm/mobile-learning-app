import { CollectionHero, TabDock, type Skin } from '@lib/skin';

import { HomeSettingsGroup } from './adapters/home/HomeSettingsGroup';
import { HomeSettingsNote } from './adapters/home/HomeSettingsNote';
import { HomeSettingsRow } from './adapters/home/HomeSettingsRow';
import { HomeSettingsScreen } from './adapters/home/HomeSettingsScreen';
import { HomeSurface } from './adapters/home/HomeSurface';
import { HomeTabBar } from './adapters/home/HomeTabBar';
import { HomeTabHeader } from './adapters/home/HomeTabHeader';
import { HomeActionSheet, HomeAgentSection, HomeEmptyState, HomeSearchField } from './adapters/home/homeTabExtras';
import { ChatTextPreview, HomeSettingsSectionTitle, HomeSettingsSpacer, OptionSheet } from './adapters/home/settingsExtras';
import { Composer, ComposerAddButton, ComposerSendButton, ComposerSuggestionList } from './adapters/chat/composer';
import { ComposerOptions } from './adapters/chat/composerOptions';
import { ChatMessageMeta, ChatMessageText, ChatSurface, ChatToolActivity, MessageBubble } from './adapters/chat/messages';
import { ChatImageViewer } from './adapters/chat/imageViewer';
import { SessionHeader } from './adapters/chat/sessionHeader';
import { HostWorkspaceList } from './adapters/workspaces/hostWorkspaceList';
import { WorkspaceActions } from './adapters/workspaces/workspaceActions';
import { WorkspaceOptions } from './adapters/workspaces/workspaceOptions';
import { SourceControl } from './adapters/sourceControl/sourceControl';
import { BottomSheet } from './adapters/sheet/BottomSheet';
import { WorkspaceTabControl } from './adapters/workspaceTabs/tabControl';
import { WorkspaceTabIcon, WorkspaceTabInput, WorkspaceTabText } from './adapters/workspaceTabs/tabParts';
import { NewTabSheet } from './adapters/chat/newTab';
import { ChatImage, SessionTabsSheet } from './adapters/chat/sessionTabs';
import { ChatSizeControl, ChatSpacingControl } from './adapters/chat/textControls';
import { PlacedInput, PlacedText, ProgressBar, Row, Stack, Text } from './adapters/layout/layout';
import { BrandMark } from './adapters/pairing/BrandMark';
import { NotificationChoices, OnboardingChoice, PairDesktopButton, PairedDesktops, PairingCodeSheet, PairingScreen, UnpairedHome } from './adapters/pairing/pairing';
import { Badge, Button, IconButton, Notice, Separator, Spinner, Switch, Textarea, TextField } from './adapters/controls/controls';
import { Chip, RangePills, SegmentedControl, Tabs, ToggleGroup } from './adapters/controls/pickers';
import { BarChart, LaneChart, LineChart, PieChart, Sparkline, StackedBarChart, TimeSeriesChart } from './adapters/charts/charts';
import { CompactHeader, CompactIconButton, CompactTabs, DenseActionRow, FloatingBar, FloatingSurface, ScreenHeader, ScreenScroll, SearchPill, CollapsingHeader, GlassFill } from './adapters/chrome/chrome';
import { AppearanceSettings } from './adapters/chrome/appearanceSettings';
import { KeyboardToolbarButton, KeyboardToolbarRail, KeyboardToolbarScroll, KeyboardToolbarTarget } from './adapters/chrome/keyboardToolbar';
import { MarqueeLabel } from './adapters/chrome/marqueeLabel';
import { MenuPanel, MenuScreenHeader } from './adapters/chrome/menu';
import { AlertDialog, ContentDialog, PageSheet, PromptDialog, Sheet, SheetHeader, SheetPager, SheetScroll } from './adapters/overlays/overlays';
import { Admonition, Card, CardContent, CardHeader, CodeBlock, DiffView, InsetGroup, ListItem, Markdown, StatTile } from './adapters/surfaces/surfaces';
import { Icon } from './adapters/controls/icon';

// Starts as the Orca set; each area replaces its entries with Tamagui ones.
export const tamaguiSkin: Skin = {
  HomeSurface,
  HomeTabBar,
  HomeTabHeader,
  HomeEmptyState,
  HomeSearchField,
  HomeAgentSection,
  HomeActionSheet,
  BrandMark,
  PairingScreen,
  PairingCodeSheet,
  PairedDesktops,
  PairDesktopButton,
  UnpairedHome,
  OnboardingChoice,
  NotificationChoices,
  ChatSurface,
  MessageBubble,
  ChatMessageText,
  ChatMessageMeta,
  ChatToolActivity,
  ChatSizeControl,
  ChatSpacingControl,
  Composer,
  ComposerAddButton,
  ComposerSuggestionList,
  ComposerSendButton,
  ComposerOptions,
  SessionTabsSheet,
  NewTabSheet,
  ChatImage,
  ChatImageViewer,
  SessionHeader,
  HostWorkspaceList,
  WorkspaceActions,
  WorkspaceOptions,
  SourceControl,
  BottomSheet,
  WorkspaceTabControl,
  WorkspaceTabText,
  WorkspaceTabInput,
  WorkspaceTabIcon,
  HomeSettingsGroup,
  HomeSettingsNote,
  HomeSettingsRow,
  HomeSettingsScreen,
  Row,
  Stack,
  Text,
  PlacedText,
  PlacedInput,
  ProgressBar,
  Button,
  TextField,
  Switch,
  Spinner,
  Icon,
  IconButton,
  Badge,
  Chip,
  SegmentedControl,
  RangePills,
  ToggleGroup,
  Tabs,
  Separator,
  Textarea,
  Card,
  CardHeader,
  CardContent,
  ListItem,
  InsetGroup,
  StatTile,
  Admonition,
  CodeBlock,
  Markdown,
  DiffView,
  Sheet,
  SheetScroll,
  SheetHeader,
  KeyboardToolbarRail,
  KeyboardToolbarButton,
  KeyboardToolbarTarget,
  KeyboardToolbarScroll,
  PageSheet,
  SheetPager,
  AlertDialog,
  PromptDialog,
  ContentDialog,
  ScreenHeader,
  ScreenScroll,
  CollapsingHeader,
  GlassFill,
  AppearanceSettings,
  CompactHeader,
  CompactIconButton,
  CompactTabs,
  DenseActionRow,
  FloatingBar,
  FloatingSurface,
  MarqueeLabel,
  TabDock,
  CollectionHero,
  MenuPanel,
  MenuScreenHeader,
  SearchPill,
  BarChart,
  LineChart,
  Sparkline,
  LaneChart,
  PieChart,
  StackedBarChart,
  TimeSeriesChart,
  Notice,
  HomeSettingsSectionTitle,
  HomeSettingsSpacer,
  ChatTextPreview,
  OptionSheet,
};

export { TamaguiThemeProvider } from './adapters/theme/TamaguiThemeProvider';
export { TamaguiRootProvider } from './adapters/theme/TamaguiRootProvider';
