import { PairedDesktops } from './adapters/PairedDesktops';
import { SourceControl } from './adapters/SourceControl';
import { WorkspaceActions } from './adapters/WorkspaceActions';
import { HostWorkspaceList } from './adapters/HostWorkspaceList';
import { WorkspaceOptions } from './adapters/WorkspaceOptions';
import { NewTabSheet } from './adapters/NewTabSheet';
import { SessionTabsSheet } from './adapters/SessionTabsSheet';
import { SessionHeader } from './adapters/SessionHeader';
import { ChatMessageText } from './adapters/ChatMessageText';
import { ChatMessageMeta } from './adapters/ChatMessageMeta';
import { HomeSurface } from './adapters/HomeSurface';
import { HomeSettingsGroup } from './adapters/HomeSettingsGroup';
import { HomeSettingsNote } from './adapters/HomeSettingsNote';
import { HomeSettingsScreen } from './adapters/HomeSettingsScreen';

import { PairingScreen } from './adapters/PairingScreen';
import { PairingCodeSheet } from './adapters/PairingCodeSheet';
import { ChatToolActivity } from './adapters/ChatToolActivity';
import { ChatSurface, ChatImage, ChatImageViewer } from './adapters/ChatImages';
import { HomeTabBar } from './adapters/HomeTabBar';
import { HomeTabHeader } from './adapters/HomeTabHeader';
import { HomeEmptyState } from './adapters/HomeEmptyState';
import { HomeAgentSection } from './adapters/HomeAgentSection';
import { HomeSearchField } from './adapters/HomeSearchField';
import { HomeActionSheet } from './adapters/HomeActionSheet';
import { HomeSettingsRow } from './adapters/HomeSettingsRow';
import {
  ComposerAddButton,
  ComposerSuggestionList,
} from './adapters/ComposerSuggestions';
import { ComposerOptions } from './adapters/ComposerOptions';
import { Composer, ComposerSendButton } from './adapters/Composer';
import { MessageBubble } from './adapters/MessageBubble';
import { UnpairedHome } from './adapters/UnpairedHome';
import { PairDesktopButton } from './adapters/PairDesktopButton';
import { BrandMark } from './adapters/BrandMark';
import { CollectionHero, TabDock, type Skin } from '@lib/skin';
import { NotificationChoices } from './core/NotificationChoices';
import { OnboardingChoice } from './adapters/OnboardingChoice';
import { BottomSheet } from './adapters/BottomSheet';
import { WorkspaceTabControl } from './adapters/WorkspaceTabControl';
import { WorkspaceTabIcon, WorkspaceTabInput, WorkspaceTabText } from './adapters/WorkspaceTabParts';
import { PlacedInput, PlacedText, ProgressBar, Row, Stack, Text } from './adapters/layout/layout';
import { Badge, Button, IconButton, Notice, Separator, Spinner, Switch, Textarea, TextField } from './adapters/controls/controls';
import { Chip, RangePills, SegmentedControl, Tabs, ToggleGroup } from './adapters/controls/pickers';
import { BarChart, LaneChart, LineChart, PieChart, Sparkline, StackedBarChart, TimeSeriesChart } from './adapters/charts/charts';
import { CompactHeader, CompactIconButton, CompactTabs, DenseActionRow, FloatingBar, FloatingSurface, AppearanceSettings, ScreenHeader, ScreenScroll, SearchPill, CollapsingHeader, GlassFill } from './adapters/chrome/chrome';
import { KeyboardToolbarButton, KeyboardToolbarRail, KeyboardToolbarScroll, KeyboardToolbarTarget } from './adapters/chrome/keyboardToolbar';
import { MarqueeLabel } from './adapters/chrome/marqueeLabel';
import { MenuPanel, MenuScreenHeader } from './adapters/chrome/menu';
import { AlertDialog, ContentDialog, PageSheet, PromptDialog, Sheet, SheetHeader, SheetPager, SheetScroll } from './adapters/overlays/overlays';
import { Admonition, Card, CardContent, CardHeader, CodeBlock, DiffView, InsetGroup, ListItem, Markdown, StatTile } from './adapters/surfaces/surfaces';
import { Icon } from './adapters/controls/Icon';
import { ChatTextPreview, HomeSettingsSectionTitle, HomeSettingsSpacer, OptionSheet } from './adapters/settingsExtras';
import { ChatSizeControl, ChatSpacingControl } from './adapters/ChatTextControls';

export const orcaSkin: Skin = {
  SourceControl,
  PairedDesktops,
  WorkspaceActions,
  HostWorkspaceList,
  WorkspaceOptions,
  ComposerOptions,
  PairingScreen,
  PairingCodeSheet,
  HomeSurface,
  HomeTabBar,
  HomeTabHeader,
  HomeEmptyState,
  HomeSearchField,
  HomeAgentSection,
  HomeActionSheet,
  HomeSettingsRow,
  HomeSettingsGroup,
  HomeSettingsNote,
  HomeSettingsScreen,
  Composer,
  ComposerSendButton,
  ComposerAddButton,
  ComposerSuggestionList,
  SessionHeader,
  NewTabSheet,
  SessionTabsSheet,
  ChatMessageText,
  ChatMessageMeta,
  ChatToolActivity,
  ChatSurface,
  ChatImage,
  ChatImageViewer,
  MessageBubble,
  BrandMark,
  PairDesktopButton,
  UnpairedHome,
  NotificationChoices,
  OnboardingChoice,
  BottomSheet,
  ChatSizeControl,
  ChatSpacingControl,
  WorkspaceTabControl,
  WorkspaceTabText,
  WorkspaceTabInput,
  WorkspaceTabIcon,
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

export { OrcaNativeAppearance, OrcaThemeProvider, useOrcaSkinTheme } from './adapters/OrcaThemeProvider';
export { OrcaRootProvider } from './adapters/OrcaRootProvider';
