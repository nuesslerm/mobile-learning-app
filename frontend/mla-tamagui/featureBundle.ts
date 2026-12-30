/** `files` are relative to the app root, as Metro reports them before serialization. */
export function assertFeatureBundle(files: readonly string[], feature: string): void {
  const unexpected = files.filter((file) => {
    if (/^app(?:\/|\?ctx=)/.test(file)) return true;
    if (!file.startsWith('features/')) return false;
    return !file.startsWith(`features/${feature}/`) &&
      !/^features\/shell\/src\/ui\/skin\/(SkinRoot\.tsx|labSkins\.empty\.ts)$/.test(file);
  });
  if (unexpected.length) {
    throw new Error(`The build of only ${feature} reached unrelated modules: ${unexpected.slice(0, 10).join(', ')}`);
  }
}
