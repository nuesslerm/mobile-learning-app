// @shopify/react-native-skia draws through CanvasKit, which has no runtime in
// jsdom. The Canvas stays a real element a test can address by testID; every
// drawing primitive is an inert span carrying its geometry as data attributes
// (a canvas has no DOM paths). The /lib/module/web subpath's LoadSkiaWeb
// resolves immediately and WithSkiaWeb swaps its fallback for getComponent()'s
// default export once that resolves.
import type { ComponentType, ReactNode } from 'react';
import { createElement, useMemo, useSyncExternalStore } from 'react';

import type { StubOf } from './types';

type Attrs = Record<string, unknown>;
type PrimitiveProps = { children?: ReactNode; testID?: string; path?: unknown; color?: string; strokeWidth?: number; style?: unknown; opacity?: number; strokeCap?: string; strokeJoin?: string; [name: string]: unknown };

const svgString = (path: unknown) =>
  typeof path === 'string'
    ? path
    : path && typeof (path as { toSVGString?: unknown }).toSVGString === 'function'
      ? (path as { toSVGString: () => string }).toSVGString()
      : path;

// Each primitive is also drawn as SVG (path, circle, text, group), so a golden of a flow test shows what the canvas holds:
// the guide letter and any stroke the test drew.
const SVG_TAG: Record<string, string> = { Image: 'image', Path: 'path', Circle: 'circle', Text: 'text', Group: 'g', Rect: 'rect', LinearGradient: 'linearGradient', RadialGradient: 'radialGradient', Shadow: 'filter' };
const DATA_PROPS = ['cx', 'cy', 'r', 'x', 'y', 'width', 'height', 'p1', 'p2', 'text'];

/** The geometry a test reads, as data attributes. */
function dataAttributes(name: string, props: PrimitiveProps): Attrs {
  const attrs: Attrs = { 'data-skia': name };
  const named = { 'data-testid': props.testID, 'data-path': props.path == null ? null : svgString(props.path), 'data-color': props.color, 'data-stroke-width': props.strokeWidth };
  for (const [key, value] of Object.entries(named)) if (value != null) attrs[key] = value;
  for (const key of DATA_PROPS) {
    const value = props[key];
    if (value != null) attrs[`data-${key}`] = typeof value === 'object' ? JSON.stringify(value) : value;
  }
  return attrs;
}

function pathShape({ path, color, style, strokeWidth, strokeCap, strokeJoin, children }: PrimitiveProps): Attrs {
  const paint = color ?? 'black';
  const d = svgString(path) ?? '';
  if (style === 'stroke')
    return { d, fill: 'none', stroke: paint, strokeWidth: strokeWidth ?? 1, ...(strokeCap ? { strokeLinecap: strokeCap } : {}), ...(strokeJoin ? { strokeLinejoin: strokeJoin } : {}) };
  return color != null || !children ? { d, fill: paint } : { d };
}

const box = ({ x, y, width, height }: PrimitiveProps): Attrs => ({ x, y, width, height });

/** What the SVG element of a primitive draws. */
const SHAPE: Record<string, (props: PrimitiveProps) => Attrs> = {
  path: pathShape,
  circle: ({ cx, cy, r, color = 'black' }) => ({ cx, cy, r, fill: color }),
  rect: (props) => ({ ...box(props), fill: props.color ?? 'black' }),
  image: (props) => ({ ...box(props), href: (props.image as { src?: unknown } | null)?.src }),
  text: ({ x, y, color = 'black' }) => ({ x, y, fill: color }),
};

const primitive = (name: string) => {
  const tag = SVG_TAG[name] ?? 'g';
  const Comp = (props: PrimitiveProps) => {
    const attrs = { ...dataAttributes(name, props), ...SHAPE[tag]?.(props), ...(props.opacity != null ? { opacity: props.opacity } : {}) };
    return createElement(tag, attrs, (tag === 'text' ? props.text : props.children) as ReactNode);
  };
  Comp.displayName = `Skia(${name})`;
  return Comp;
};

const Canvas = ({ children, testID, style }: PrimitiveProps) =>
  createElement(
    'div',
    {
      'data-skia-canvas': true,
      ...(testID != null ? { 'data-testid': testID } : {}),
      style: { position: 'relative', width: '100%', height: '100%', ...(typeof style === 'object' && !Array.isArray(style) ? style : {}) },
    },
    createElement('svg', { width: '100%', height: '100%', style: { position: 'absolute', inset: 0, overflow: 'visible' } }, children)
  );
Canvas.displayName = 'Skia(Canvas)';

const Skia = {
  Path: {
    MakeFromSVGString: (d: string) => ({ toSVGString: () => d }),
    Make: () => ({ toSVGString: () => '' }),
  },
  Color: (c: unknown) => c,
};

const LoadSkiaWeb = () => Promise.resolve(true);

type Loaded = { default?: ComponentType } | ComponentType;
function componentResource(getComponent: () => Promise<Loaded>) {
  const listeners = new Set<() => void>();
  let component: ComponentType | null = null;
  let started = false;
  return {
    subscribe(notify: () => void) {
      listeners.add(notify);
      if (!started) {
        started = true;
        void Promise.resolve()
          .then(getComponent)
          .then((module) => {
            component = ((module as { default?: ComponentType })?.default ?? module) as ComponentType;
            listeners.forEach((listen) => listen());
          }, () => undefined);
      }
      return () => listeners.delete(notify);
    },
    snapshot: () => component,
  };
}

const WithSkiaWeb = ({ getComponent, fallback }: { getComponent: () => Promise<Loaded>; fallback?: ReactNode }) => {
  const resource = useMemo(() => componentResource(getComponent), [getComponent]);
  const Component = useSyncExternalStore(resource.subscribe, resource.snapshot, () => null);
  return Component ? createElement(Component) : fallback ?? null;
};
WithSkiaWeb.displayName = 'Skia(WithSkiaWeb)';

const Path = primitive('Path');
const Circle = primitive('Circle');
const Group = primitive('Group');
const Rect = primitive('Rect');
const Line = primitive('Line');
const Text = primitive('Text');
// A shader child paints its Path in a canvas; here it stays an inert element inside it.
const LinearGradient = primitive('LinearGradient');
const RadialGradient = primitive('RadialGradient');
const Shadow = primitive('Shadow');
const vec = (x = 0, y?: number) => ({ x, y: y ?? x });
const Image = primitive('Image');
const BlendColor = primitive('BlendColor');
// The loaded image is the source itself, so a test reads which layer a part drew.
const useImage = (source: unknown) => (source == null ? null : { src: source });

// LoadSkiaWeb and WithSkiaWeb live on the package's /lib/module/web subpath, not its root, so only the root names are checked.
const root = { Canvas, Path, Circle, Group, Rect, Line, Text, LinearGradient, RadialGradient, Shadow, vec, Skia, Image, BlendColor, useImage } satisfies StubOf<typeof import('@shopify/react-native-skia')>;
const mod = { ...root, LoadSkiaWeb, WithSkiaWeb };

export default mod;
export { Canvas, Path, Circle, Group, Rect, Line, Text, LinearGradient, RadialGradient, Shadow, vec, Skia, Image, BlendColor, useImage, LoadSkiaWeb, WithSkiaWeb };
