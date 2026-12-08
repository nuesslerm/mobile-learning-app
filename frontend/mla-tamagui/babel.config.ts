/**
 * Deliberately far smaller than mobile-learning-app's 86-line config.
 *
 * That file needs mutually-exclusive overrides to keep NativeWind's
 * `cssInterop` away from `@gorhom/bottom-sheet` and
 * `react-native-gesture-handler` -- cssInterop-wrapped views break
 * `NativeViewGestureHandler`, and there is a related Reanimated `measure()`
 * crash. Tamagui does not wrap components at the JSX-runtime level, so that
 * entire class of conflict does not exist here.
 */
module.exports = function babelConfig(api: { cache: (enabled: boolean) => void }) {
  api.cache(true);
  return {
    presets: [
      [
        'babel-preset-expo',
        {
          // zustand/middleware reads `import.meta.env` to detect Redux
          // DevTools. In a classic (non-module) web bundle that is a
          // SyntaxError at PARSE time, so zustand's own `try/catch` around it
          // never runs -- the whole chunk fails to evaluate and every store in
          // it is dead. What that looks like from outside is an app that
          // renders its first screen and then ignores every tap, with one
          // console error nobody is reading. This rewrites it to
          // `globalThis.__ExpoImportMetaRegistry`.
          unstable_transformImportMeta: true,
        },
      ],
    ],
  };
};
