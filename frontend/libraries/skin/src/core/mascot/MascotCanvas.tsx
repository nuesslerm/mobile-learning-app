import { BlendColor, Canvas, Group, Image, Path, RadialGradient, Shadow, Skia, useImage, vec, type SkPath } from '@shopify/react-native-skia';
import type { ComponentProps, ReactNode } from 'react';
import { useDerivedValue, withSpring, type SharedValue } from 'react-native-reanimated';

import { mascotArt, type MascotLayerArt } from './arts';

import { composeMascot, resolvePaint, shapePath, type MascotLayer } from './compose';
import { STATUS_COLORS, statusOfPose, type MascotPose, type MascotStatus, type MascotStyle, type Point, type Shape } from './rig';
import { mascotRig } from './rigs';
import { RENDERED_LAYERS, type LayerSource } from './renderedLayers';

type GroupProps = ComponentProps<typeof Group>;
export type MascotTransform = GroupProps['transform'];

/** A part as the drawing hands it over, in the rig's 100 x 100 units: a host may wrap it in its own animated Group. */
export interface MascotPartSlot {
  layer: MascotLayer;
  origin: Point;
  children: ReactNode;
}
export type RenderMascotPart = (slot: MascotPartSlot) => ReactNode;

// Light from the top left: a sheen at the crown fading to a little shadow at the far side, on every body alike.
const SHADE = ['rgba(255,255,255,0.55)', 'rgba(255,255,255,0.08)', 'rgba(255,255,255,0)', 'rgba(20,16,48,0.18)'];
const SHADE_STOPS = [0, 0.22, 0.55, 1];
const SHADE_CENTER = vec(36, 32);

// Parsed once per path string and kept: a pose change re-renders, a frame never does, and neither rebuilds a path.
const paths = new Map<string, SkPath>();
function skPath(shape: Shape): SkPath {
  const d = shapePath(shape);
  let path = paths.get(d);
  if (!path) {
    path = Skia.Path.MakeFromSVGString(d) ?? Skia.Path.Make();
    paths.set(d, path);
  }
  return path;
}

function ShapeView({ shape, status }: { shape: Shape; status: MascotStatus }) {
  const path = skPath(shape);
  const fill = resolvePaint(shape.fill, status);
  const stroke = resolvePaint(shape.stroke, status);
  return (
    <>
      {fill && fill !== 'none' ? (
        <Path path={path} color={fill} opacity={shape.opacity}>
          {shape.shade ? <Shadow dx={0} dy={2.4} blur={2.6} color="rgba(10,8,30,0.28)" /> : null}
        </Path>
      ) : null}
      {fill && shape.shade ? (
        <Path path={path}>
          <RadialGradient c={SHADE_CENTER} r={62} colors={SHADE} positions={SHADE_STOPS} />
        </Path>
      ) : null}
      {stroke ? (
        <Path path={path} color={stroke} opacity={shape.opacity} style="stroke" strokeWidth={shape.width ?? 1} strokeCap="round" strokeJoin="round" />
      ) : null}
    </>
  );
}

const vectorArt: MascotLayerArt = ({ layer, status }) => layer.shapes.map((shape, at) => <ShapeView key={at} shape={shape} status={status} />);

function LayerImage({ source, tint }: { source: LayerSource; tint?: string }) {
  const image = useImage(source);
  if (!image) return null;
  return (
    <Image image={image} x={0} y={0} width={100} height={100} fit="fill">
      {tint ? <BlendColor color={tint} mode="modulate" /> : null}
    </Image>
  );
}

/** Which Blender layer a part draws; the accent (antenna, steam, leaves) is baked into the body but Bolt's bulb, tinted by status. */
function renderedLayer(layer: MascotLayer): string | null {
  switch (layer.part) {
    case 'eyes':
    case 'mouth':
      return `${layer.part}-${layer.variant}`;
    case 'accent':
      return 'bulb';
    case 'badge':
      return null;
    default:
      return layer.part;
  }
}

// The Blender set (blender/mascots.py): each part a pre-lit image of the full box. The badge stays vector.
const renderedArt: MascotLayerArt = ({ rig, layer, status }) => {
  const name = renderedLayer(layer);
  const source = name ? RENDERED_LAYERS[rig.id]?.[name] : undefined;
  if (source === undefined) return name === null ? vectorArt({ rig, layer, status }) : null;
  return <LayerImage source={source} tint={name === 'bulb' ? STATUS_COLORS[status] : undefined} />;
};

/** The pose's motion, as UI-thread values: the wave turns the left arm, `legs` swings both legs, `blink` squashes the eyes. */
export interface MascotMotion {
  wave: Readonly<SharedValue<number>>;
  blink: Readonly<SharedValue<number>>;
  legs: Readonly<SharedValue<number>>;
}

const LIMB_SPRING = { damping: 12, stiffness: 180 };
const DEG = Math.PI / 180;

/** A part whose turn is derived on the UI thread: the pose's angle, sprung when the pose changes, plus the motion. */
function MovingPart({ slot, motion }: { slot: MascotPartSlot; motion: MascotMotion }) {
  const { layer, origin, children } = slot;
  const target = layer.rotate;
  const part = layer.part;
  const base = useDerivedValue(() => withSpring(target, LIMB_SPRING), [target]);
  const transform = useDerivedValue(() => {
    const extra = part === 'armL' ? motion.wave.value * 22 : part === 'legL' || part === 'legR' ? motion.legs.value : 0;
    return [{ rotate: (base.value + extra) * DEG }, { scaleY: part === 'eyes' ? motion.blink.value : 1 }];
  }, [part]);
  return (
    <Group transform={transform} origin={vec(origin.x, origin.y)}>
      {children}
    </Group>
  );
}

const stillPart: RenderMascotPart = ({ layer, origin, children }) => (
  <Group transform={[{ rotate: (layer.rotate * Math.PI) / 180 }]} origin={vec(origin.x, origin.y)}>
    {children}
  </Group>
);

export interface MascotDrawingProps {
  mascot: string;
  /** Defaults to the vector rig; an unregistered style draws as vector. */
  look?: MascotStyle;
  pose: MascotPose;
  status?: MascotStatus;
  renderPart?: RenderMascotPart;
  /** Moves the parts on the UI thread; without it the figure is drawn still in its pose. */
  motion?: MascotMotion;
}

/** The mascot's part groups in the rig's 100 x 100 units, for a Canvas the caller owns. */
export function MascotDrawing({ mascot, look = 'vector', pose, status, motion, renderPart = motion ? (slot) => <MovingPart slot={slot} motion={motion} /> : stillPart }: MascotDrawingProps) {
  const shown = status ?? statusOfPose(pose);
  const rig = mascotRig(mascot);
  const art = mascotArt(look) ?? (look === 'rendered' ? renderedArt : vectorArt);
  return composeMascot(rig, pose, shown)
    .filter((layer) => layer.shapes.length > 0)
    .map((layer, index) => (
      <Group key={`${layer.part}-${index}`}>
        {renderPart({
          layer,
          origin: layer.origin,
          children: art({ rig, layer, status: shown }),
        })}
      </Group>
    ));
}

export interface MascotFigureProps extends MascotDrawingProps {
  /** The figure's width and height in points. */
  size: number;
  /** Room around the figure, in points, for a pose or a swing that reaches past its box. */
  pad?: number;
  /** A whole-figure transform (a swing, a squish, a mirror), about `origin` in points within the figure. */
  transform?: MascotTransform;
  origin?: Point;
  testID?: string;
}

/** One mascot on a Skia canvas of its own. Import it through `figure`: on web this module waits for CanvasKit. */
export function MascotFigure({ size, pad = 0, transform, origin, testID, ...drawing }: MascotFigureProps) {
  const side = size + pad * 2;
  return (
    <Canvas pointerEvents="none" style={{ width: side, height: side }} testID={testID}>
      <Group transform={[{ translateX: pad }, { translateY: pad }]}>
        <Group transform={transform} origin={origin ? vec(origin.x, origin.y) : undefined}>
          <Group transform={[{ scale: size / 100 }]}>
            <MascotDrawing {...drawing} />
          </Group>
        </Group>
      </Group>
    </Canvas>
  );
}

/** One mascot in several poses side by side, on a single canvas: a browser allows only a few live canvases. */
export interface MascotStripProps {
  mascot: string;
  look?: MascotStyle;
  poses: readonly MascotPose[];
  size: number;
  gap: number;
  testID?: string;
}

export function MascotStrip({ mascot, look, poses, size, gap, testID }: MascotStripProps) {
  const width = poses.length * size + (poses.length - 1) * gap;
  return (
    <Canvas pointerEvents="none" style={{ width, height: size }} testID={testID}>
      {poses.map((pose, index) => (
        <Group key={pose} transform={[{ translateX: index * (size + gap) }, { scale: size / 100 }]}>
          <MascotDrawing mascot={mascot} look={look} pose={pose} />
        </Group>
      ))}
    </Canvas>
  );
}
