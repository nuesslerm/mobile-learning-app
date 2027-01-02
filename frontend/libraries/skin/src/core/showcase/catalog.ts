import type { ComponentType } from 'react';

export type ShowcaseGroupId =
  | 'basics'
  | 'inputs'
  | 'surfaces'
  | 'overlays'
  | 'navigation'
  | 'charts'
  | 'coding-agent'
  | 'workspaces'
  | 'home'
  | 'settings'
  | 'pairing'
  | 'mascots';

export type ShowcaseItemMeta = {
  id: string;
  group: ShowcaseGroupId;
  title: string;
  /** `screen`: the example is a whole screen, shown at a phone's height in a frame inside the list instead of squeezed to its content. */
  frame?: 'screen';
  /** `page`: its states draw on the whole screen (an open sheet or dialog), so isolated mode gives each the page and a reader takes the page. */
  specimen?: 'page';
  /** The showcase states the item declares; isolated mode shows one of them alone on the page. */
  states?: readonly string[];
};

export type ShowcaseState = {
  id: string;
  Component: ComponentType;
  /** `fill`: the component takes the width it is given, so isolated mode gives it the page's. */
  width?: 'fill';
};

export type ShowcaseItem = Omit<ShowcaseItemMeta, 'states'> & {
  Component: ComponentType;
  states?: readonly ShowcaseState[];
};

export const SHOWCASE_GROUPS: { id: ShowcaseGroupId; title: string }[] = [
  { id: 'basics', title: 'Basics' },
  { id: 'inputs', title: 'Inputs' },
  { id: 'surfaces', title: 'Lists and surfaces' },
  { id: 'overlays', title: 'Overlays' },
  { id: 'navigation', title: 'Navigation' },
  { id: 'charts', title: 'Charts' },
  { id: 'coding-agent', title: 'Coding agent' },
  { id: 'workspaces', title: 'Workspaces and tabs' },
  { id: 'home', title: 'Home' },
  { id: 'settings', title: 'Settings' },
  { id: 'pairing', title: 'Pairing and onboarding' },
  { id: 'mascots', title: 'Mascots' },
];

export const SHOWCASE_CATALOG: ShowcaseItemMeta[] = [
  { id: 'colors', group: 'basics', title: 'Colors', states: ['theme'] },
  { id: 'text', group: 'basics', title: 'Text', states: ['title', 'heading', 'large', 'body', 'strong', 'muted', 'small', 'code', 'danger'] },
  { id: 'badge', group: 'basics', title: 'Badge', states: ['neutral', 'accent', 'muted', 'success', 'warning', 'danger', 'outline'] },
  { id: 'button', group: 'basics', title: 'Button', states: ['primary', 'with-icon', 'secondary', 'outline', 'plain', 'success', 'danger', 'pill', 'compact', 'selected', 'disabled'] },
  { id: 'icon-button', group: 'basics', title: 'IconButton', states: ['ghost', 'outline', 'primary', 'secondary', 'danger', 'small', 'disabled'] },
  { id: 'icon', group: 'basics', title: 'Icon', states: ['default', 'filled'] },
  { id: 'placed-text', group: 'basics', title: 'PlacedText', states: ['default'] },
  { id: 'separator', group: 'basics', title: 'Separator', states: ['default'] },
  { id: 'spinner', group: 'basics', title: 'Spinner', states: ['small', 'large'] },
  { id: 'row', group: 'basics', title: 'Row', states: ['default', 'spread'] },
  { id: 'stack', group: 'basics', title: 'Stack', states: ['default', 'raised'] },
  { id: 'text-field', group: 'inputs', title: 'TextField', states: ['empty', 'filled', 'plain', 'secure'] },
  { id: 'switch', group: 'inputs', title: 'Switch', states: ['on', 'off', 'disabled'] },
  { id: 'segmented-control', group: 'inputs', title: 'SegmentedControl', states: ['filled', 'thumb', 'neutral', 'dense', 'compact', 'three', 'second'] },
  { id: 'chip', group: 'inputs', title: 'Chip', states: ['default', 'selected', 'with-icon', 'selected-with-icon', 'small', 'strong'] },
  { id: 'range-pills', group: 'inputs', title: 'RangePills', states: ['picked', 'none'] },
  { id: 'placed-input', group: 'inputs', title: 'PlacedInput', states: ['empty', 'filled'] },
  { id: 'textarea', group: 'inputs', title: 'Textarea', states: ['empty', 'filled', 'disabled'] },
  { id: 'toggle-group', group: 'inputs', title: 'ToggleGroup', states: ['first-chosen', 'second-chosen', 'small'] },
  { id: 'card', group: 'surfaces', title: 'Card', states: ['default', 'accent', 'danger', 'warning'] },
  { id: 'list', group: 'surfaces', title: 'Lists' },
  { id: 'list-item', group: 'surfaces', title: 'ListItem', states: ['standalone', 'opens', 'selected', 'disabled', 'grouped', 'setting'] },
  { id: 'inset-group', group: 'surfaces', title: 'InsetGroup', states: ['solid', 'transparent', 'flush', 'indented-lines', 'slot'] },
  { id: 'stat-tile', group: 'surfaces', title: 'StatTile', states: ['default'] },
  { id: 'card-header', group: 'surfaces', title: 'CardHeader', states: ['title', 'title-and-detail'] },
  { id: 'card-content', group: 'surfaces', title: 'CardContent', states: ['default', 'tight', 'loose'] },
  { id: 'progress-bar', group: 'surfaces', title: 'ProgressBar', states: ['empty', 'half', 'full'] },
  { id: 'notice', group: 'surfaces', title: 'Notice', states: ['default'] },
  { id: 'admonition', group: 'surfaces', title: 'Admonition', states: ['info', 'success', 'warning', 'error', 'untitled'] },
  { id: 'alert-dialog', group: 'overlays', title: 'AlertDialog', specimen: 'page', states: ['default', 'destructive'] },
  { id: 'prompt-dialog', group: 'overlays', title: 'PromptDialog', specimen: 'page', states: ['empty', 'filled'] },
  { id: 'sheet', group: 'overlays', title: 'Sheet', specimen: 'page', states: ['two-heights', 'compact', 'no-backdrop'] },
  { id: 'sheet-header', group: 'overlays', title: 'SheetHeader', states: ['title', 'with-close', 'leading-and-trailing'] },
  { id: 'sheet-scroll', group: 'overlays', title: 'SheetScroll', specimen: 'page', states: ['rows'] },
  { id: 'sheet-pager', group: 'overlays', title: 'SheetPager', states: ['first-page', 'one-page'] },
  { id: 'bottom-sheet', group: 'overlays', title: 'BottomSheet', specimen: 'page', states: ['open'] },
  { id: 'page-sheet', group: 'overlays', title: 'PageSheet', specimen: 'page', states: ['open'] },
  { id: 'content-dialog', group: 'overlays', title: 'ContentDialog', specimen: 'page', states: ['default', 'with-subtitle-and-actions', 'scrolling'] },
  { id: 'option-sheet', group: 'overlays', title: 'OptionSheet', specimen: 'page', states: ['one-selected', 'none-selected'] },
  { id: 'glass-picker', group: 'overlays', title: 'Glass approval picker' },
  { id: 'compact-navigation', group: 'navigation', title: 'Compact navigation' },
  { id: 'compact-tabs', group: 'navigation', title: 'CompactTabs', states: ['first-selected', 'second-selected', 'with-accent'] },
  { id: 'compact-header', group: 'navigation', title: 'CompactHeader', states: ['title', 'back-with-actions'] },
  { id: 'compact-icon-button', group: 'navigation', title: 'CompactIconButton', states: ['default', 'filled', 'emphasis', 'disabled'] },
  { id: 'dense-action-row', group: 'navigation', title: 'DenseActionRow', states: ['compact', 'comfortable', 'problem', 'problem-medium', 'problem-hard'] },
  { id: 'floating-surface', group: 'navigation', title: 'FloatingSurface', states: ['regular', 'subtle', 'overlay', 'card'] },
  { id: 'floating-bar', group: 'navigation', title: 'FloatingBar', states: ['default'] },
  { id: 'search-pill', group: 'navigation', title: 'SearchPill', states: ['empty', 'filled', 'with-cancel'] },
  { id: 'marquee-label', group: 'navigation', title: 'MarqueeLabel', states: ['fits', 'overflows'] },
  { id: 'menu-panel', group: 'navigation', title: 'MenuPanel', states: ['closed'] },
  { id: 'tab-dock', group: 'navigation', title: 'TabDock', states: ['five-tabs', 'three-tabs'] },
  { id: 'collection-hero', group: 'navigation', title: 'CollectionHero', states: ['default', 'with-progress', 'compact'] },
  { id: 'screen-header', group: 'navigation', title: 'ScreenHeader', states: ['title', 'with-back', 'with-subtitle', 'drawer', 'with-actions'] },
  {
    id: 'menu-screen-header',
    group: 'navigation',
    title: 'MenuScreenHeader',
    states: ['title', 'with-back-and-menu', 'with-actions-and-menu', 'two-groups', 'busy', 'with-status'],
  },
  { id: 'screen-scroll', group: 'navigation', title: 'ScreenScroll', states: ['default'] },
  { id: 'collapsing-header', group: 'navigation', title: 'CollapsingHeader', states: ['expanded'] },
  { id: 'glass-fill', group: 'navigation', title: 'GlassFill', states: ['in-control'] },
  { id: 'keyboard-toolbar-button', group: 'navigation', title: 'KeyboardToolbarButton', states: ['label', 'icon', 'icon-and-label', 'accent', 'success', 'danger', 'disabled', 'compact'] },
  { id: 'keyboard-toolbar-rail', group: 'navigation', title: 'KeyboardToolbarRail', states: ['default', 'compact', 'with-leading'] },
  { id: 'keyboard-toolbar-target', group: 'navigation', title: 'KeyboardToolbarTarget', specimen: 'page', states: ['keyboard-down', 'keyboard-up'] },
  { id: 'keyboard-toolbar-scroll', group: 'navigation', title: 'KeyboardToolbarScroll', specimen: 'page', states: ['rows'] },
  { id: 'drawer', group: 'navigation', title: 'Navigation drawer' },
  { id: 'tabs', group: 'navigation', title: 'Tabs', states: ['track', 'underline', 'five', 'second', 'third'] },
  { id: 'line-chart', group: 'charts', title: 'LineChart', states: ['plain', 'with-header', 'with-threshold-and-band', 'with-times', 'success'] },
  { id: 'bar-chart', group: 'charts', title: 'BarChart', states: ['plain', 'with-header', 'with-threshold', 'distribution'] },
  { id: 'sparkline', group: 'charts', title: 'Sparkline', states: ['default', 'success', 'wide'] },
  { id: 'lane-chart', group: 'charts', title: 'LaneChart', states: ['default', 'picked', 'with-summary'] },
  { id: 'pie-chart', group: 'charts', title: 'PieChart', states: ['default', 'small', 'empty'] },
  { id: 'stacked-bar-chart', group: 'charts', title: 'StackedBarChart', states: ['default', 'empty'] },
  { id: 'time-series-chart', group: 'charts', title: 'TimeSeriesChart', states: ['default', 'with-threshold', 'empty'] },
  { id: 'code-block', group: 'coding-agent', title: 'CodeBlock', states: ['plain', 'titled', 'copyable'] },
  { id: 'markdown', group: 'coding-agent', title: 'Markdown', states: ['prose', 'fenced', 'copyable'] },
  { id: 'diff-view', group: 'coding-agent', title: 'DiffView', states: ['one-file', 'two-files'] },
  { id: 'composer', group: 'coding-agent', title: 'Composer', states: ['empty', 'draft'] },
  { id: 'composer-add-button', group: 'coding-agent', title: 'ComposerAddButton', states: ['default'] },
  { id: 'composer-send-button', group: 'coding-agent', title: 'ComposerSendButton', states: ['disabled', 'ready'] },
  { id: 'session-header', group: 'coding-agent', title: 'SessionHeader', states: ['connected'] },
  { id: 'message-bubble', group: 'coding-agent', title: 'MessageBubble', states: ['assistant', 'user'] },
  { id: 'chat-message-text', group: 'coding-agent', title: 'ChatMessageText', states: ['assistant', 'user'] },
  { id: 'chat-message-meta', group: 'coding-agent', title: 'ChatMessageMeta', states: ['copy', 'with-time'] },
  { id: 'chat-tool-activity', group: 'coding-agent', title: 'ChatToolActivity', states: ['finished', 'working', 'opened'] },
  { id: 'chat-surface', group: 'coding-agent', title: 'ChatSurface', specimen: 'page', states: ['conversation'] },
  { id: 'chat-image', group: 'coding-agent', title: 'ChatImage', states: ['loaded', 'waiting', 'unavailable'] },
  { id: 'chat-image-viewer', group: 'coding-agent', title: 'ChatImageViewer', specimen: 'page', states: ['open'] },
  { id: 'chat-text-preview', group: 'coding-agent', title: 'ChatTextPreview', states: ['default'] },
  { id: 'chat-size-control', group: 'coding-agent', title: 'ChatSizeControl', states: ['default'] },
  { id: 'chat-spacing-control', group: 'coding-agent', title: 'ChatSpacingControl', states: ['default', 'labelled'] },
  { id: 'composer-suggestion-list', group: 'coding-agent', title: 'ComposerSuggestionList', states: ['commands-and-skills', 'files'] },
  { id: 'composer-options', group: 'coding-agent', title: 'ComposerOptions', specimen: 'page', states: ['closed', 'models', 'effort'] },
  { id: 'host-workspace-list', group: 'workspaces', title: 'HostWorkspaceList', specimen: 'page', states: ['grouped', 'offline', 'empty'] },
  { id: 'source-control', group: 'workspaces', title: 'SourceControl', specimen: 'page', states: ['changes', 'pull-request', 'no-pull-request', 'commits', 'commit', 'file-review'] },
  { id: 'workspace-actions', group: 'workspaces', title: 'WorkspaceActions', specimen: 'page', states: ['open', 'pinned-and-unread', 'statuses'] },
  { id: 'workspace-options', group: 'workspaces', title: 'WorkspaceOptions', specimen: 'page', states: ['closed', 'open', 'page'] },
  { id: 'new-tab-sheet', group: 'workspaces', title: 'NewTabSheet', specimen: 'page', states: ['open'] },
  { id: 'session-tabs-sheet', group: 'workspaces', title: 'SessionTabsSheet', specimen: 'page', states: ['open', 'failed'] },
  { id: 'workspace-tab-control', group: 'workspaces', title: 'WorkspaceTabControl', states: ['default', 'selected', 'terminal', 'terminal-selected', 'terminal-disabled', 'browser-tool', 'browser-tool-disabled', 'browser-key'] },
  { id: 'workspace-tab-text', group: 'workspaces', title: 'WorkspaceTabText', states: ['default'] },
  { id: 'workspace-tab-input', group: 'workspaces', title: 'WorkspaceTabInput', states: ['default'] },
  { id: 'workspace-tab-icon', group: 'workspaces', title: 'WorkspaceTabIcon', states: ['default'] },
  { id: 'home-tab-header', group: 'home', title: 'HomeTabHeader', states: ['title', 'with-actions', 'with-menu-and-actions'] },
  { id: 'home-tab-bar', group: 'home', title: 'HomeTabBar', states: ['default', 'with-badge'] },
  { id: 'home-empty-state', group: 'home', title: 'HomeEmptyState', states: ['title', 'with-message'] },
  { id: 'home-agent-section', group: 'home', title: 'HomeAgentSection', states: ['every-status'] },
  { id: 'home-search-field', group: 'home', title: 'HomeSearchField', states: ['empty', 'filled'] },
  { id: 'home-surface', group: 'home', title: 'HomeSurface', specimen: 'page', states: ['agents'] },
  { id: 'home-action-sheet', group: 'home', title: 'HomeActionSheet', specimen: 'page', states: ['open'] },
  { id: 'home-settings-row', group: 'settings', title: 'HomeSettingsRow', states: ['opens', 'with-value', 'switch-on', 'switch-off', 'with-action', 'selected', 'disabled'] },
  { id: 'home-settings-group', group: 'settings', title: 'HomeSettingsGroup', states: ['with-icons', 'plain'] },
  { id: 'home-settings-note', group: 'settings', title: 'HomeSettingsNote', states: ['default'] },
  { id: 'home-settings-section-title', group: 'settings', title: 'HomeSettingsSectionTitle', states: ['default'] },
  { id: 'home-settings-spacer', group: 'settings', title: 'HomeSettingsSpacer', states: ['medium', 'large'] },
  { id: 'home-settings-screen', group: 'settings', title: 'HomeSettingsScreen', specimen: 'page', states: ['default'] },
  { id: 'appearance-settings', group: 'settings', title: 'AppearanceSettings', specimen: 'page', states: ['default'] },
  { id: 'paired-desktops', group: 'pairing', title: 'PairedDesktops', states: ['none', 'online', 'offline'] },
  { id: 'pairing-screen', group: 'pairing', title: 'PairingScreen', specimen: 'page', states: ['asks-for-camera', 'camera-refused', 'connecting', 'failed'] },
  { id: 'pairing-code-sheet', group: 'pairing', title: 'PairingCodeSheet', specimen: 'page', states: ['open'] },
  { id: 'pair-desktop-button', group: 'pairing', title: 'PairDesktopButton', states: ['default'] },
  { id: 'unpaired-home', group: 'pairing', title: 'UnpairedHome', specimen: 'page', states: ['default'] },
  { id: 'onboarding-choice', group: 'pairing', title: 'OnboardingChoice', states: ['primary', 'plain', 'busy', 'disabled'] },
  { id: 'notification-choices', group: 'pairing', title: 'NotificationChoices', states: ['default', 'enabling'] },
  { id: 'brand-mark', group: 'pairing', title: 'BrandMark', states: ['default', 'large'] },
  { id: 'mascots', group: 'mascots', title: 'All mascots' },
  { id: 'mascot-pip', group: 'mascots', title: 'Pip' },
  { id: 'mascot-bolt', group: 'mascots', title: 'Bolt' },
  { id: 'mascot-wisp', group: 'mascots', title: 'Wisp' },
  { id: 'mascot-brew', group: 'mascots', title: 'Brew' },
  { id: 'mascot-sprout', group: 'mascots', title: 'Sprout' },
];
