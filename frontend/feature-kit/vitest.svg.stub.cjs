// Stand-in for `react-native-svg` in unit tests of skins: its source is Flow syntax vite-node cannot parse.
'use strict';
const shape = (name) => name;
const Svg = 'Svg';
module.exports = { __esModule: true, default: Svg, Svg, Path: shape('Path'), Circle: shape('Circle'), Ellipse: shape('Ellipse'), Line: shape('Line'), Polygon: shape('Polygon'), Polyline: shape('Polyline'), Rect: shape('Rect'), G: shape('G'), Defs: shape('Defs'), LinearGradient: shape('LinearGradient'), Stop: shape('Stop'), Text: shape('Text'), Circle2: shape('Circle') };
