/** Bottom spacing below a floating/pill dock: tucks slightly on iOS home indicator, clears the full Android system nav bar. */
export function computeDockBottomPadding(bottomInset: number, os: string): number {
  if (os === 'android') return Math.max(bottomInset + 10, 14);
  return Math.max(bottomInset - 14, 10);
}

/** ScrollView bottom clearance beneath a floating dock bar. */
export function computeDockScrollPaddingBottom(bottomInset: number, os: string): number {
  return bottomInset + (os === 'android' ? 170 : 150);
}
