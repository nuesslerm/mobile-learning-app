/** Paths relative to the app root, as reported by Metro before serialization. */
export function assertReaderBundle(files: readonly string[]): void {
  const unexpected = files.filter((file) => {
    if (/^app(?:\/|\?ctx=)/.test(file)) return true;
    if (!file.startsWith('features/')) return false;
    return !file.startsWith('features/reader/') &&
      !/^features\/shell\/src\/ui\/skin\/(SkinRoot\.tsx|labSkins\.empty\.ts)$/.test(file);
  });
  if (unexpected.length) {
    throw new Error(`Reader-only build reached unrelated modules: ${unexpected.slice(0, 10).join(', ')}`);
  }
}
