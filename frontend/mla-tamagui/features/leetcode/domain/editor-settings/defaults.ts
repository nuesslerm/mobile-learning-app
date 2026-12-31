import type { RunnerChoice } from '../ports';

/** What each editor setting is until the person changes it. */
export const DEFAULT_RUNNER: RunnerChoice = 'device';
export const DEFAULT_AUTOCOMPLETE = true;
export const DEFAULT_BLOCK_VIEW = false;
export const DEFAULT_CURSOR_HANDLE = false;
export const DEFAULT_SYMBOL_BAR_SHOWN = true;

export const RAIL_STYLES = ['classic', 'symbols'] as const;
export type RailStyle = (typeof RAIL_STYLES)[number];
export const DEFAULT_RAIL_STYLE: RailStyle = 'symbols';
