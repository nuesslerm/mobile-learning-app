// Expo Go puts the update group before /--/. Only the portion after it can name a screen.
export function isBareLaunch(path: string): boolean {
  const clean = path.split(/[?#]/)[0];
  const mount = clean.indexOf('/--/');
  if (mount >= 0) return clean.length === mount + 4;
  if (/^https:\/\/u\.expo\.dev\/[^/]+\/group\/[^/]+\/?$/i.test(clean)) return true;
  if (/^exps?:\/\//i.test(clean)) return true;
  return clean === '' || clean === '/' || /^https?:\/\/[^/]+\/?$/i.test(clean);
}

export function launchDestination(current: string, baked: string | undefined, url: string | null) {
  if (current !== '/' && current !== baked) return;
  const path = url?.match(/^exps?:\/\/[^?#]+?\/--\/([^/?#\\][^?#\\]*)([?#].*)?$/i);
  if (path && !path[1].includes(':')) {
    const target = '/' + path[1] + (path[2] ?? '');
    return target === current ? undefined : target;
  }
  return current === '/' && baked && baked !== '/' ? baked : undefined;
}
