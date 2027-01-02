export const equalShare = 50;
export const minShare = 30;
export const maxShare = 100 - minShare;

export function codeShare(percent: number) {
  return Math.max(minShare, Math.min(maxShare, Math.round(percent)));
}

export function draggedShare(start: number, deltaX: number, width: number, side: string) {
  const change = (deltaX * 100) / width;
  return codeShare(start + (side === 'Left' ? -change : change));
}
