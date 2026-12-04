import type { ComponentType } from 'react';

export type ShowcaseGroupId =
  | 'basics'
  | 'inputs'
  | 'surfaces'
  | 'overlays'
  | 'navigation'
  | 'coding-agent';

export type ShowcaseItemMeta = {
  id: string;
  group: ShowcaseGroupId;
  title: string;
};

export type ShowcaseItem = ShowcaseItemMeta & {
  Component: ComponentType;
};

export const SHOWCASE_GROUPS: { id: ShowcaseGroupId; title: string }[] = [
  { id: 'basics', title: 'Basics' },
  { id: 'inputs', title: 'Inputs' },
  { id: 'surfaces', title: 'Lists and surfaces' },
  { id: 'overlays', title: 'Overlays' },
  { id: 'navigation', title: 'Navigation' },
  { id: 'coding-agent', title: 'Coding agent' },
];

export const SHOWCASE_CATALOG: ShowcaseItemMeta[] = [
  { id: 'text', group: 'basics', title: 'Text' },
  { id: 'badge', group: 'basics', title: 'Badge' },
  { id: 'button', group: 'basics', title: 'Button' },
  { id: 'icon-button', group: 'basics', title: 'IconButton' },
  { id: 'icon', group: 'basics', title: 'Icon' },
  { id: 'separator', group: 'basics', title: 'Separator' },
  { id: 'spinner', group: 'basics', title: 'Spinner' },
  { id: 'text-field', group: 'inputs', title: 'TextField' },
  { id: 'switch', group: 'inputs', title: 'Switch' },
  { id: 'segmented-control', group: 'inputs', title: 'SegmentedControl' },
  { id: 'chip', group: 'inputs', title: 'Chip' },
  { id: 'card', group: 'surfaces', title: 'Card' },
  { id: 'list', group: 'surfaces', title: 'Lists' },
  { id: 'stat-tile', group: 'surfaces', title: 'StatTile' },
  { id: 'alert-dialog', group: 'overlays', title: 'AlertDialog' },
  { id: 'prompt-dialog', group: 'overlays', title: 'PromptDialog' },
  { id: 'sheet', group: 'overlays', title: 'Bottom sheet' },
  { id: 'glass-picker', group: 'overlays', title: 'Glass approval picker' },
  { id: 'compact-navigation', group: 'navigation', title: 'Compact navigation' },
  { id: 'drawer', group: 'navigation', title: 'Navigation drawer' },
  { id: 'code-block', group: 'coding-agent', title: 'CodeBlock' },
  { id: 'markdown', group: 'coding-agent', title: 'Markdown' },
  { id: 'diff-view', group: 'coding-agent', title: 'DiffView' },
  { id: 'composer', group: 'coding-agent', title: 'Composer' },
];
