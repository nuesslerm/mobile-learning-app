import { build } from 'esbuild';
import { resolve } from 'node:path';

const app = resolve('frontend/mla-tamagui');
const result = await build({
  entryPoints: ['clis/pipeline/data/rca/readerLesson.tsx'],
  nodePaths: [resolve(app, 'node_modules')],
  bundle:true, minify:true, write:false, jsx:'automatic',
  define: { 'process.env.NODE_ENV':'"production"', __DEV__:'false' },
  alias: { 'react-native':'react-native-web', 'reader':resolve(app,'features/reader') },
  plugins: [{
    name:'dashboard-host',
    setup(esbuild) {
      // The dashboard embeds the lesson only. Native navigation and safe areas belong to the app.
      esbuild.onResolve({filter:/^(@lib\/skin\/ui|\.\/useScreen|react-native-svg)$/},({path})=>({path,namespace:'host'}));
      esbuild.onLoad({filter:/.*/,namespace:'host'},({path})=>({
        resolveDir:app,
        contents: {
          '@lib/skin/ui':"export {Text as PlacedText} from 'react-native-web';export const Icon='span'",
          './useScreen':"export {useWindowDimensions as useScreen} from 'react-native-web'",
          'react-native-svg':"export default 'svg';export const Path='path'",
        }[path],
      }));
    }
  }]
});
process.stdout.write(result.outputFiles[0].text);
