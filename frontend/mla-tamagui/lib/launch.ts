// Expo Go puts the update group before /--/. Only the portion after it can name a screen.
export function isBareLaunch(path: string): boolean {
  const clean = path.split(/[?#]/)[0];
  const mount = clean.indexOf('/--/');
  if (mount >= 0) return clean.length === mount + 4;
  if (/^https:\/\/u\.expo\.dev\/[^/]+\/group\/[^/]+\/?$/i.test(clean)) return true;
  if (/^exps?:\/\//i.test(clean)) return true;
  return clean === '' || clean === '/' || /^https?:\/\/[^/]+\/?$/i.test(clean);
}
