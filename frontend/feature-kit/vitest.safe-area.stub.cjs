// Stand-in for `react-native-safe-area-context` in unit tests of skins.
'use strict';
module.exports = { __esModule: true, useSafeAreaInsets: () => ({ top: 0, bottom: 0, left: 0, right: 0 }), SafeAreaProvider: ({ children }) => children };
