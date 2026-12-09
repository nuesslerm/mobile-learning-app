export type Breakpoint = 'compact' | 'regular' | 'wide';

/** Window widths in points where the layout changes: under `regular` a phone, from `wide` a desktop. */
export const BREAKPOINTS = { regular: 600, wide: 1024 } as const;

export function breakpointOf(width: number): Breakpoint {
  if (width >= BREAKPOINTS.wide) return 'wide';
  return width >= BREAKPOINTS.regular ? 'regular' : 'compact';
}
