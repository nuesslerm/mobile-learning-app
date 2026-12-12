// The Babel transformer for a bundle, chosen by its platform: Tamagui's compiler for iOS and Android, the plain one for
// the web, where the Metro plugin of Tamagui 3.3.3 flattens an element to class names and drops the CSS for them.
module.exports = ({ web, native }: { web: string; native: string }) => {
  const of = (platform: string) => require(platform === 'web' ? web : native);
  return {
    transform: (args: { options: { platform: string } }) => of(args.options.platform).transform(args),
    getCacheKey: () => [web, native].map((path) => `${path}:${require(path).getCacheKey?.() ?? ''}`).join('|'),
  };
};
