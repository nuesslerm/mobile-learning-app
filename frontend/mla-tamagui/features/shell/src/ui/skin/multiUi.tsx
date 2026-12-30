import { DESIGN_LABELS, SkinThemeProvider, useSkinTheme, type ScreenScrollProps, type Skin, type SkinId } from '@lib/skin';
import { createContext, createElement, useContext, useMemo, useState, type Attributes, type ComponentProps, type ComponentType, type ReactNode } from 'react';
import { ScrollView } from 'react-native';

import { resolveBootSkin } from './bootSkin';
import { OrcaNativeAppearance, SKIN_BUNDLES, labRoot, useOrcaSkinTheme } from './labSkins';
import { withLeading } from './leadingUi';
import { RenderSkinContext, useRenderSkin } from './renderSkin';

const bundles = SKIN_BUNDLES!;
const { tamagui, orca } = bundles;
const tamaguiHeaders = withLeading(tamagui.ui);
const orcaHeaders = withLeading(orca.ui);

export const skinName = resolveBootSkin();
export const skin = bundles[skinName].skin;
export const debugStores = tamagui.ui.debugStores;
export const RootProvider = tamagui.Root;
export const PlacedText = labRoot('PlacedText', tamagui.ui.PlacedText);
export const PlacedInput = labRoot('PlacedInput', tamagui.ui.PlacedInput);

function ThemeSelection({ children }: { children: ReactNode }) {
  const skinId = useRenderSkin();
  const tamaguiTheme = useSkinTheme();
  const orcaTheme = useOrcaSkinTheme();
  const theme = useMemo(() => {
    if (skinId === 'tamagui') return tamaguiTheme;
    if (skinId === 'orca') return orcaTheme;
    return { ...orcaTheme, appearanceName: DESIGN_LABELS[skinId] };
  }, [skinId, tamaguiTheme, orcaTheme]);
  return (
    <SkinThemeProvider value={theme}>
      {skinId !== 'tamagui' && <OrcaNativeAppearance />}
      {children}
    </SkinThemeProvider>
  );
}

export function ThemeProvider({ children }: { children: ReactNode }) {
  return <tamagui.Theme><ThemeSelection>{children}</ThemeSelection></tamagui.Theme>;
}

export function useThemeMode() {
  const skinId = useRenderSkin();
  const mode = tamagui.ui.useThemeMode();
  return skinId === 'tamagui' ? mode : 'system';
}

export function useNativeHeaderHeight() {
  const skinId = useRenderSkin();
  const height = tamagui.ui.useNativeHeaderHeight();
  return skinId === 'tamagui' ? height : undefined;
}

export function useReducedMotion() {
  const skinId = useRenderSkin();
  const tamaguiMotion = tamagui.ui.useReducedMotion();
  const orcaMotion = orca.ui.useReducedMotion();
  return skinId === 'tamagui' ? tamaguiMotion : orcaMotion;
}

export function useScreenHeaderOptions(props: Parameters<typeof tamaguiHeaders.useScreenHeaderOptions>[0]) {
  const skinId = useRenderSkin();
  const tamaguiOptions = tamaguiHeaders.useScreenHeaderOptions(props);
  const orcaOptions = orcaHeaders.useScreenHeaderOptions(props);
  return skinId === 'tamagui' ? tamaguiOptions : orcaOptions;
}

export function ScreenHeader(props: ComponentProps<Skin['ScreenHeader']>) {
  const Header = useRenderSkin() === 'tamagui' ? tamaguiHeaders.ScreenHeader : orcaHeaders.ScreenHeader;
  return <Header {...props} />;
}

export function HomeTabHeader(props: ComponentProps<Skin['HomeTabHeader']>) {
  const Header = useRenderSkin() === 'tamagui' ? tamaguiHeaders.HomeTabHeader : orcaHeaders.HomeTabHeader;
  return <Header {...props} />;
}

const scrollContent = { paddingVertical: 16, gap: 12 };

export function ScreenScroll({ children, underHeader, testID }: ScreenScrollProps) {
  const usesNativeHeader = useRenderSkin() === 'tamagui';
  const insets = tamagui.ui.useScrollUnder(usesNativeHeader && Boolean(underHeader));
  return <ScrollView {...insets} testID={testID} contentContainerStyle={scrollContent}>{children}</ScrollView>;
}

function entry<K extends keyof Skin>(name: K): ComponentType<ComponentProps<Skin[K]>> {
  return function SkinEntry(props) {
    const Component = bundles[useRenderSkin()].skin[name] as ComponentType<typeof props>;
    return createElement(Component, props as Attributes & typeof props);
  };
}

function overlay<P extends object>(
  component: (skin: Skin) => ComponentType<P>,
  isOpen: (props: P) => boolean,
): ComponentType<P> {
  return function SkinOverlay(props) {
    const active = useRenderSkin();
    const open = isOpen(props);
    const [session, setSession] = useState({ open, skin: active });
    // Keep an open overlay mounted so its native presentation and in-progress input survive.
    const skinId = open && !session.open ? active : session.skin;
    if (open !== session.open) setSession({ open, skin: skinId });
    const Overlay = component(bundles[skinId].skin);
    return <RenderSkinContext.Provider value={skinId}><Overlay {...props} /></RenderSkinContext.Provider>;
  };
}

const KeyboardLayoutSkin = createContext<SkinId | null>(null);

export function KeyboardToolbarTarget(props: ComponentProps<Skin['KeyboardToolbarTarget']>) {
  const active = useRenderSkin();
  // Changing the keyboard host would remount the editor, including its WebView and undo history.
  const [mountedSkin] = useState(active);
  const Target = bundles[mountedSkin].skin.KeyboardToolbarTarget;
  return <KeyboardLayoutSkin.Provider value={mountedSkin}><Target {...props} /></KeyboardLayoutSkin.Provider>;
}

export function KeyboardToolbarScroll(props: ComponentProps<Skin['KeyboardToolbarScroll']>) {
  const active = useRenderSkin();
  const skinId = useContext(KeyboardLayoutSkin) ?? active;
  const Scroll = bundles[skinId].skin.KeyboardToolbarScroll;
  return <Scroll {...props} />;
}

export function CollapsingHeader(props: ComponentProps<Skin['CollapsingHeader']>) {
  const active = useRenderSkin();
  const [mountedSkin] = useState(active);
  const Header = bundles[mountedSkin].skin.CollapsingHeader;
  return <Header {...props} />;
}

export const PairedDesktops = entry('PairedDesktops');
export const SourceControl = entry('SourceControl');
export const WorkspaceActions = entry('WorkspaceActions');
export const HostWorkspaceList = entry('HostWorkspaceList');
export const WorkspaceOptions = entry('WorkspaceOptions');
export const PairingScreen = entry('PairingScreen');
export const PairingCodeSheet = entry('PairingCodeSheet');
export const NewTabSheet = entry('NewTabSheet');
export const SessionTabsSheet = entry('SessionTabsSheet');
export const SessionHeader = entry('SessionHeader');
export const ChatMessageText = entry('ChatMessageText');
export const ChatMessageMeta = entry('ChatMessageMeta');
export const ChatToolActivity = entry('ChatToolActivity');
export const ChatSurface = entry('ChatSurface');
export const ChatImage = entry('ChatImage');
export const ChatImageViewer = entry('ChatImageViewer');
export const MessageBubble = entry('MessageBubble');
export const Composer = entry('Composer');
export const ComposerAddButton = entry('ComposerAddButton');
export const ComposerSuggestionList = entry('ComposerSuggestionList');
export const ComposerOptions = entry('ComposerOptions');
export const ComposerSendButton = entry('ComposerSendButton');
export const HomeSettingsGroup = entry('HomeSettingsGroup');
export const HomeSettingsScreen = entry('HomeSettingsScreen');
export const HomeSettingsNote = entry('HomeSettingsNote');
export const HomeSurface = entry('HomeSurface');
export const HomeTabBar = entry('HomeTabBar');
export const HomeEmptyState = entry('HomeEmptyState');
export const HomeAgentSection = entry('HomeAgentSection');
export const HomeSearchField = entry('HomeSearchField');
export const HomeActionSheet = entry('HomeActionSheet');
export const HomeSettingsRow = entry('HomeSettingsRow');
export const BrandMark = entry('BrandMark');
export const PairDesktopButton = entry('PairDesktopButton');
export const UnpairedHome = entry('UnpairedHome');
export const OnboardingChoice = entry('OnboardingChoice');
export const NotificationChoices = entry('NotificationChoices');
export const BottomSheet = overlay((skin) => skin.BottomSheet, (props) => props.visible !== false);
export const ChatSizeControl = entry('ChatSizeControl');
export const ChatSpacingControl = entry('ChatSpacingControl');
export const WorkspaceTabControl = entry('WorkspaceTabControl');
export const WorkspaceTabText = entry('WorkspaceTabText');
export const WorkspaceTabInput = entry('WorkspaceTabInput');
export const WorkspaceTabIcon = entry('WorkspaceTabIcon');
export const Icon = entry('Icon');
export const Text = entry('Text');
export const ProgressBar = entry('ProgressBar');
export const Button = entry('Button');
export const TextField = entry('TextField');
export const Switch = entry('Switch');
export const Spinner = entry('Spinner');
export const Notice = entry('Notice');
export const IconButton = entry('IconButton');
export const Badge = entry('Badge');
export const Chip = entry('Chip');
export const SegmentedControl = entry('SegmentedControl');
export const RangePills = entry('RangePills');
export const ToggleGroup = entry('ToggleGroup');
export const Tabs = entry('Tabs');
export const Separator = entry('Separator');
export const Textarea = entry('Textarea');
export const Card = entry('Card');
export const CardHeader = entry('CardHeader');
export const CardContent = entry('CardContent');
export const ListItem = entry('ListItem');
export const InsetGroup = entry('InsetGroup');
export const StatTile = entry('StatTile');
export const Admonition = entry('Admonition');
export const CodeBlock = entry('CodeBlock');
export const Markdown = entry('Markdown');
export const DiffView = entry('DiffView');
export const Sheet = overlay((skin) => skin.Sheet, (props) => props.open);
export const SheetScroll = entry('SheetScroll');
export const SheetHeader = entry('SheetHeader');
export const KeyboardToolbarRail = entry('KeyboardToolbarRail');
export const KeyboardToolbarButton = entry('KeyboardToolbarButton');
export const PageSheet = overlay((skin) => skin.PageSheet, (props) => props.open);
export const SheetPager = entry('SheetPager');
export const AlertDialog = overlay((skin) => skin.AlertDialog, (props) => props.open);
export const PromptDialog = overlay((skin) => skin.PromptDialog, (props) => props.open);
export const ContentDialog = overlay((skin) => skin.ContentDialog, (props) => props.open);
export const GlassFill = entry('GlassFill');
export const AppearanceSettings = entry('AppearanceSettings');
export const CompactHeader = entry('CompactHeader');
export const CompactIconButton = entry('CompactIconButton');
export const CompactTabs = entry('CompactTabs');
export const DenseActionRow = entry('DenseActionRow');
export const FloatingBar = entry('FloatingBar');
export const FloatingSurface = entry('FloatingSurface');
export const MarqueeLabel = entry('MarqueeLabel');
export const TabDock = entry('TabDock');
export const CollectionHero = entry('CollectionHero');
export const MenuPanel = entry('MenuPanel');
export const MenuScreenHeader = entry('MenuScreenHeader');
export const SearchPill = entry('SearchPill');
export const BarChart = entry('BarChart');
export const LineChart = entry('LineChart');
export const Sparkline = entry('Sparkline');
export const LaneChart = entry('LaneChart');
export const PieChart = entry('PieChart');
export const StackedBarChart = entry('StackedBarChart');
export const TimeSeriesChart = entry('TimeSeriesChart');
export const HomeSettingsSectionTitle = entry('HomeSettingsSectionTitle');
export const HomeSettingsSpacer = entry('HomeSettingsSpacer');
export const ChatTextPreview = entry('ChatTextPreview');
export const OptionSheet = overlay((skin) => skin.OptionSheet, () => true);
