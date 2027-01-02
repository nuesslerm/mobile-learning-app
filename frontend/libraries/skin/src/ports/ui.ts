import type { ComponentType, ReactNode } from 'react';

import type { ScreenHeaderProps } from './Chrome';
import type { Skin } from './Skin';

// The bundler resolves this module to the skin the build was made for (EXPO_PUBLIC_SKIN): these lines only give the names their types.

/** Which skin the build carries. */
export declare const skinName: 'tamagui' | 'orca' | 'rn' | 'shadcn';
/** The build's skin as one object, for what draws every entry of it (the gallery). */
export declare const skin: Skin;
/** A top bar as the options of a navigator's screen, for a layout that declares its screens' headers. */
export declare function useScreenHeaderOptions(props: ScreenHeaderProps): Record<string, unknown>;
/** Light, dark or the device's, as the person chose it in this skin; the shell follows it outside any theme provider. */
export declare function useThemeMode(): 'light' | 'dark' | 'system';
/** The height of the platform's own bar over the screen, where the skin hands the header to it and it is measured. */
export declare function useNativeHeaderHeight(): number | undefined;
/** Whether the person asked the device for less motion; false until it has answered. */
export declare function useReducedMotion(): boolean;
/** The skin's own stores a debugging tool may show, by name. */
export declare const debugStores: Record<string, unknown>;
/** What the build's skin needs around the whole app, outside every screen. */
export declare const RootProvider: ComponentType<{ children: ReactNode }>;
/** The build's theme provider, which the root hands to `ActiveSkinThemeProvider`. */
export declare const ThemeProvider: ComponentType<{ children: ReactNode }>;

export declare const PairedDesktops: Skin['PairedDesktops'];
export declare const SourceControl: Skin['SourceControl'];
export declare const WorkspaceActions: Skin['WorkspaceActions'];
export declare const HostWorkspaceList: Skin['HostWorkspaceList'];
export declare const WorkspaceOptions: Skin['WorkspaceOptions'];
export declare const PairingScreen: Skin['PairingScreen'];
export declare const PairingCodeSheet: Skin['PairingCodeSheet'];
export declare const NewTabSheet: Skin['NewTabSheet'];
export declare const SessionTabsSheet: Skin['SessionTabsSheet'];
export declare const SessionHeader: Skin['SessionHeader'];
export declare const ChatMessageText: Skin['ChatMessageText'];
export declare const ChatMessageMeta: Skin['ChatMessageMeta'];
export declare const ChatToolActivity: Skin['ChatToolActivity'];
export declare const ChatSurface: Skin['ChatSurface'];
export declare const ChatImage: Skin['ChatImage'];
export declare const ChatImageViewer: Skin['ChatImageViewer'];
export declare const MessageBubble: Skin['MessageBubble'];
export declare const Composer: Skin['Composer'];
export declare const ComposerAddButton: Skin['ComposerAddButton'];
export declare const ComposerSuggestionList: Skin['ComposerSuggestionList'];
export declare const ComposerOptions: Skin['ComposerOptions'];
export declare const ComposerSendButton: Skin['ComposerSendButton'];
export declare const HomeSettingsGroup: Skin['HomeSettingsGroup'];
export declare const HomeSettingsScreen: Skin['HomeSettingsScreen'];
export declare const HomeSettingsNote: Skin['HomeSettingsNote'];
export declare const HomeSurface: Skin['HomeSurface'];
export declare const HomeTabBar: Skin['HomeTabBar'];
export declare const HomeTabHeader: Skin['HomeTabHeader'];
export declare const HomeEmptyState: Skin['HomeEmptyState'];
export declare const HomeAgentSection: Skin['HomeAgentSection'];
export declare const HomeSearchField: Skin['HomeSearchField'];
export declare const HomeActionSheet: Skin['HomeActionSheet'];
export declare const HomeSettingsRow: Skin['HomeSettingsRow'];
export declare const BrandMark: Skin['BrandMark'];
export declare const PairDesktopButton: Skin['PairDesktopButton'];
export declare const UnpairedHome: Skin['UnpairedHome'];
export declare const OnboardingChoice: Skin['OnboardingChoice'];
export declare const NotificationChoices: Skin['NotificationChoices'];
export declare const BottomSheet: Skin['BottomSheet'];
export declare const ChatSizeControl: Skin['ChatSizeControl'];
export declare const ChatSpacingControl: Skin['ChatSpacingControl'];
export declare const WorkspaceTabControl: Skin['WorkspaceTabControl'];
export declare const WorkspaceTabText: Skin['WorkspaceTabText'];
export declare const WorkspaceTabInput: Skin['WorkspaceTabInput'];
export declare const WorkspaceTabIcon: Skin['WorkspaceTabIcon'];
export declare const Icon: Skin['Icon'];
export declare const Text: Skin['Text'];
export declare const PlacedText: Skin['PlacedText'];
export declare const PlacedInput: Skin['PlacedInput'];
export declare const ProgressBar: Skin['ProgressBar'];
export declare const Button: Skin['Button'];
export declare const TextField: Skin['TextField'];
export declare const Switch: Skin['Switch'];
export declare const Spinner: Skin['Spinner'];
export declare const Notice: Skin['Notice'];
export declare const IconButton: Skin['IconButton'];
export declare const Badge: Skin['Badge'];
export declare const Chip: Skin['Chip'];
export declare const SegmentedControl: Skin['SegmentedControl'];
export declare const ToggleGroup: Skin['ToggleGroup'];
export declare const Tabs: Skin['Tabs'];
export declare const RangePills: Skin['RangePills'];
export declare const Separator: Skin['Separator'];
export declare const Textarea: Skin['Textarea'];
export declare const Card: Skin['Card'];
export declare const CardHeader: Skin['CardHeader'];
export declare const CardContent: Skin['CardContent'];
export declare const ListItem: Skin['ListItem'];
export declare const InsetGroup: Skin['InsetGroup'];
export declare const StatTile: Skin['StatTile'];
export declare const Admonition: Skin['Admonition'];
export declare const CodeBlock: Skin['CodeBlock'];
export declare const Markdown: Skin['Markdown'];
export declare const DiffView: Skin['DiffView'];
export declare const Sheet: Skin['Sheet'];
export declare const SheetScroll: Skin['SheetScroll'];
export declare const SheetHeader: Skin['SheetHeader'];
export declare const KeyboardToolbarRail: Skin['KeyboardToolbarRail'];
export declare const KeyboardToolbarButton: Skin['KeyboardToolbarButton'];
export declare const KeyboardToolbarTarget: Skin['KeyboardToolbarTarget'];
export declare const KeyboardToolbarScroll: Skin['KeyboardToolbarScroll'];
export declare const PageSheet: Skin['PageSheet'];
export declare const SheetPager: Skin['SheetPager'];
export declare const AlertDialog: Skin['AlertDialog'];
export declare const PromptDialog: Skin['PromptDialog'];
export declare const ContentDialog: Skin['ContentDialog'];
export declare const ScreenHeader: Skin['ScreenHeader'];
export declare const ScreenScroll: Skin['ScreenScroll'];
export declare const CollapsingHeader: Skin['CollapsingHeader'];
export declare const GlassFill: Skin['GlassFill'];
export declare const AppearanceSettings: Skin['AppearanceSettings'];
export declare const CompactHeader: Skin['CompactHeader'];
export declare const CompactIconButton: Skin['CompactIconButton'];
export declare const CompactTabs: Skin['CompactTabs'];
export declare const DenseActionRow: Skin['DenseActionRow'];
export declare const FloatingBar: Skin['FloatingBar'];
export declare const FloatingSurface: Skin['FloatingSurface'];
export declare const MarqueeLabel: Skin['MarqueeLabel'];
export declare const TabDock: Skin['TabDock'];
export declare const CollectionHero: Skin['CollectionHero'];
export declare const MenuPanel: Skin['MenuPanel'];
export declare const MenuScreenHeader: Skin['MenuScreenHeader'];
export declare const SearchPill: Skin['SearchPill'];
export declare const BarChart: Skin['BarChart'];
export declare const LineChart: Skin['LineChart'];
export declare const Sparkline: Skin['Sparkline'];
export declare const LaneChart: Skin['LaneChart'];
export declare const PieChart: Skin['PieChart'];
export declare const StackedBarChart: Skin['StackedBarChart'];
export declare const TimeSeriesChart: Skin['TimeSeriesChart'];
export declare const HomeSettingsSectionTitle: Skin['HomeSettingsSectionTitle'];
export declare const HomeSettingsSpacer: Skin['HomeSettingsSpacer'];
export declare const ChatTextPreview: Skin['ChatTextPreview'];
export declare const OptionSheet: Skin['OptionSheet'];
