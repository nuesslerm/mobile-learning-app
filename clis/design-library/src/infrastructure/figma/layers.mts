// The drawing half of every generated canvas: a packed layer tree (`Tree`) becomes frames, texts and vectors. The
// library's component sets and the app's screens are both drawn with it.

export type Colour = string | [string, number];
// A number is a place in the data's `colours`: a dark and light pair, painted through its Scheme variable.
export type Ink = Colour | number;
type Side = 0 | [number, Ink];

export interface Tree {
  b: [number, number, number, number];
  p?: string;
  n?: string;
  v?: number;
  f?: Ink;
  tx?: string;
  fs?: [number, number];
  // The family the page named, when it is not the system font.
  ff?: string;
  ln?: number;
  // The line height the page set; the box is only as tall as the glyphs on its lines.
  lh?: number;
  // The text breaks its lines itself, where the page broke them.
  br?: 1;
  // The whole points the text's width reaches on the page, where its box on whole pixels reaches another.
  rw?: number;
  bx?: 1;
  tn?: 1;
  // The page cuts the text off in its box, with an ellipsis.
  cu?: 1;
  // The space the page sets between letters, in pixels, on top of the font's own.
  ls?: number;
  a?: 'c' | 'r';
  s?: Side | Side[];
  // The shadows of the box, first on top: [x, y, blur, spread, colour, 1 where it falls inside the box].
  e?: [number, number, number, number, Ink, 0 | 1][];
  r?: number | number[];
  // A picture that fills the box, by its name among those that came with the program.
  i?: string;
  o?: number;
  c?: 1;
  // A flex box as auto-layout: [h | v, gap, padding (one number or top, right, bottom, left), justify, align, hugs].
  l?: [string, number, number | number[], string, string, string?];
  // Inside an auto-layout: which way the box fills it (`f-`, `-f`, `ff`), or `ab` where it stands out of the flow.
  z?: string;
  ab?: 1;
  k?: Tree[];
}

export interface Paint {
  type: 'SOLID';
  visible?: boolean;
  color: { r: number; g: number; b: number };
  opacity: number;
  boundVariables?: { color?: unknown };
}

export interface Effect {
  type: 'INNER_SHADOW' | 'DROP_SHADOW';
  color: { r: number; g: number; b: number; a: number };
  offset: { x: number; y: number };
  radius: number;
  spread: number;
  visible: boolean;
  blendMode: 'NORMAL';
}

export interface Variable {
  id: string;
  name: string;
  variableCollectionId: string;
  setValueForMode(mode: string, value: unknown): void;
}

export interface FontName {
  family: string;
  style: string;
}

export interface CanvasNode {
  fills?: unknown;
  strokes?: unknown;
  children?: readonly CanvasNode[];
  id: string;
  name: string;
  type: string;
  x: number;
  y: number;
  width: number;
  height: number;
  opacity: number;
  constraints: { horizontal: string; vertical: string };
  layoutPositioning?: string;
  absoluteBoundingBox: { x: number; y: number; width: number; height: number };
  parent?: { layoutMode?: string } | null;
  layoutSizingHorizontal?: string;
  layoutSizingVertical?: string;
  remove(): void;
}

export interface Parent {
  children: readonly CanvasNode[];
  appendChild(node: CanvasNode): void;
  insertChild(index: number, node: CanvasNode): void;
}

export interface Frame extends Omit<CanvasNode, 'children'>, Parent {
  fills: Paint[];
  strokes: Paint[];
  effects: Effect[];
  strokeAlign: string;
  strokeTopWeight: number;
  strokeRightWeight: number;
  strokeBottomWeight: number;
  strokeLeftWeight: number;
  topLeftRadius: number;
  topRightRadius: number;
  bottomRightRadius: number;
  bottomLeftRadius: number;
  clipsContent: boolean;
  layoutMode: string;
  layoutWrap: string;
  itemSpacing: number;
  counterAxisSpacing: number;
  paddingLeft: number;
  paddingRight: number;
  paddingTop: number;
  paddingBottom: number;
  primaryAxisSizingMode: string;
  counterAxisSizingMode: string;
  primaryAxisAlignItems: string;
  counterAxisAlignItems: string;
  strokesIncludedInLayout: boolean;
  minWidth?: number | null;
  minHeight?: number | null;
  resize(width: number, height: number): void;
  // A component's own: a box an instance can be given content of its own in, and the property of the set it belongs to.
  createSlot(name: string): Frame;
  componentPropertyReferences?: { characters?: string; slotContentId?: string } | null;
  findAll(wanted: (node: CanvasNode) => boolean): CanvasNode[];
  // A component set's own: the properties its variants' layers take their values from.
  componentPropertyDefinitions: Record<string, { type: string; defaultValue: unknown }>;
  addComponentProperty(name: string, type: 'TEXT', value: string): string;
  deleteComponentProperty(id: string): void;
}

export interface Text extends CanvasNode {
  fontName: FontName;
  fontSize: number;
  characters: string;
  lineHeight: { unit: 'PIXELS'; value: number };
  letterSpacing: { unit: 'PIXELS'; value: number };
  fills: Paint[];
  textAutoResize: string;
  textAlignHorizontal: string;
  textTruncation: 'DISABLED' | 'ENDING';
  componentPropertyReferences?: { characters?: string } | null;
  textCase?: 'UPPER';
  resize(width: number, height: number): void;
}

export interface Page extends Parent {
  id: string;
  name: string;
}

// What drawing needs of the canvas; each program declares the rest it uses.
interface Canvas {
  loadFontAsync(font: FontName): Promise<void>;
  createFrame(): Frame;
  createText(): Text;
  createNodeFromSvg(svg: string): Frame;
}

// An icon's markup, and where its colours are pairs, the pair of each.
export type Icon = string | [string, Record<string, number>];

export interface TextFit {
  variant: string;
  text: string;
  web: number;
  figma: number;
}

declare const figma: Canvas;

const STYLES: Record<number, string[]> = {
  100: ['Thin'],
  200: ['Extra Light', 'ExtraLight', 'Ultralight'],
  300: ['Light'],
  400: ['Regular'],
  500: ['Medium'],
  600: ['Semi Bold', 'Semibold', 'SemiBold'],
  700: ['Bold'],
  800: ['Extra Bold', 'ExtraBold', 'Heavy'],
  900: ['Black'],
};

// A fixed-width family a canvas may lack, with the one drawn in its place: such a text is spaced to the page's width.
const STAND_INS: Record<string, string> = { Menlo: 'Roboto Mono', 'SF Mono': 'Roboto Mono', Monaco: 'Roboto Mono', 'ui-monospace': 'Roboto Mono', monospace: 'Roboto Mono' };

// The system font spaces its letters by size (its `trak` table, in 1/2048 em); Figma's SF Pro does not.
const TRACKING: Record<string, [number, number][]> = {
  'SF Pro': [[6, 82], [9, 38], [10, 24], [11, 12], [12, 0], [13, -12], [14, -22], [15, -32], [16, -40], [17, -52], [20, -46], [22, -24], [24, 6], [28, 28], [32, 26], [36, 21], [50, 14], [64, 7], [80, 0]],
};
const PINS: Record<string, string> = { l: 'MIN', r: 'MAX', c: 'CENTER', s: 'STRETCH', x: 'SCALE' };
export function paint(colour: Colour): Paint {
  const [hex, alpha] = typeof colour === 'string' ? [colour, 1] : colour;
  const n = Number.parseInt(hex.slice(1), 16);
  return { type: 'SOLID', color: { r: ((n >> 16) & 255) / 255, g: ((n >> 8) & 255) / 255, b: (n & 255) / 255 }, opacity: alpha };
}

function tracking(family: string, size: number): number {
  const table = TRACKING[family] ?? [[0, 0]];
  const above = table.findIndex(([at]) => at >= size);
  const [high, units] = table[above < 0 ? table.length - 1 : above];
  const [low, before] = above > 0 ? table[above - 1] : [high, units];
  const between = high === low ? units : before + ((units - before) * (size - low)) / (high - low);
  return (between * size) / 2048;
}
const face = (family: string | undefined, weight: number) => `${family ?? ''}/${weight}`;

function faces(tree: Tree, into: Map<string, [string | undefined, number]>): Map<string, [string | undefined, number]> {
  if (tree.fs) into.set(face(tree.ff, tree.fs[1]), [tree.ff, tree.fs[1]]);
  for (const child of tree.k ?? []) faces(child, into);
  return into;
}

async function loadFace(family: string, weight: number): Promise<FontName | undefined> {
  for (const style of STYLES[weight] ?? ['Regular']) {
    const font = { family, style };
    if (await figma.loadFontAsync(font).then(() => true, () => false)) return font;
  }
  return undefined;
}

export interface Fonts {
  loaded: Map<string, FontName>;
  standIns: Record<string, string>;
}

// The canvas makes a text box whole points tall, so a line of a fraction more would not fit the box the page drew.
const pitchOf = (tree: Tree) => (tree.lh ? Math.round(tree.lh) : undefined);

function sidesOf(tree: Tree): Side[] {
  const border = tree.s ?? 0;
  return Array.isArray(border) && border.length === 4 ? (border as Side[]) : [border as Side, border as Side, border as Side, border as Side];
}

export type Inks = { ink: (colour: Ink) => Paint; shade: (colour: Ink, lengths: number[], inside: boolean) => Effect };
// The way into a box from its top, right, bottom and left side.
const INWARD = [[0, 1], [-1, 0], [0, -1], [1, 0]];

// One stroke has one colour: a side in another colour is an inner shadow as deep as the side is wide, which shows on a fill.
export function paintBorder(node: Frame, tree: Tree, { ink, shade }: Inks): void {
  const sides = sidesOf(tree);
  const first = sides.find((side): side is [number, Ink] => side !== 0);
  const apart = (side: Side): side is [number, Ink] => side !== 0 && JSON.stringify(side[1]) !== JSON.stringify(first?.[1]);
  node.strokes = first ? [ink(first[1])] : [];
  node.strokeAlign = 'INSIDE';
  [node.strokeTopWeight, node.strokeRightWeight, node.strokeBottomWeight, node.strokeLeftWeight] = sides.map((side) => (side === 0 || apart(side) ? 0 : side[0]));
  const edges = sides.flatMap((side, at) => (apart(side) ? [shade(side[1], [INWARD[at][0] * side[0], INWARD[at][1] * side[0], 0, 0], true)] : []));
  node.effects = [...edges, ...(tree.e ?? []).map(([x, y, blur, spread, colour, inside]) => shade(colour, [x, y, blur, spread], inside === 1))];
}

export function paintFrame(node: Frame, tree: Tree, inks: Inks): void {
  const [, , width, height] = tree.b;
  node.resize(Math.max(width, 0.01), Math.max(height, 0.01));
  node.fills = tree.f !== undefined ? [inks.ink(tree.f)] : [];
  node.clipsContent = tree.c === 1;
  const radii = typeof tree.r === 'number' ? [tree.r, tree.r, tree.r, tree.r] : (tree.r ?? [0, 0, 0, 0]);
  [node.topLeftRadius, node.topRightRadius, node.bottomRightRadius, node.bottomLeftRadius] = radii;
  paintBorder(node, tree, inks);
  node.opacity = tree.o ?? 1;
}

export async function loadFonts(trees: Tree[], system: string): Promise<Fonts> {
  const used = new Map<string, [string | undefined, number]>();
  for (const tree of trees) faces(tree, used);
  const fonts: Fonts = { loaded: new Map(), standIns: {} };
  for (const [key, [named, weight]] of used) {
    const family = named ?? system;
    const other = STAND_INS[family];
    const own = await loadFace(family, weight);
    const font = own ?? (other ? await loadFace(other, weight) : undefined);
    if (!font) throw new Error(`the font ${family} has no style for weight ${weight} that this file can load`);
    if (!own && other) fonts.standIns[family] = other;
    fonts.loaded.set(key, font);
  }
  return fonts;
}


export interface Kit {
  icons: Icon[];
  // The canvas family the system font is drawn in, and every face loaded.
  font: string;
  fonts: Fonts;
  pens: Inks;
  // Binds an icon's colours to their pairs; false where it cannot.
  bindIcon?: (node: CanvasNode, inks: Record<string, number>) => boolean;
  // The fill that shows a picture the capture kept beside the tree.
  picture?: (name: string) => Paint;
}

export interface Drawn {
  texts: TextFit[];
  uneven: string[];
}

/** Draws a tree into a parent whose corner stands at the origin given; `variant` names it in the report. */
export type Draw = (tree: Tree, parent: Parent, originX: number, originY: number, variant: string) => void;

/** Gives a text the box the page gave it: how it grows, and the spacing that makes it as wide. */
function sizeText(text: ReturnType<typeof figma.createText>, tree: Tree, standsIn: boolean): void {
  const [, , width, height] = tree.b;
  const lines = tree.ln ?? 1;
  // A field's text keeps the field's box whatever its words need; wrapped text keeps its width and grows down.
  const wraps = lines > 1 && !tree.br;
  text.textAutoResize = tree.bx || tree.cu ? 'NONE' : wraps ? 'HEIGHT' : 'WIDTH_AND_HEIGHT';
  if (text.textAutoResize !== 'WIDTH_AND_HEIGHT') {
    text.resize(width, height);
    return;
  }
  // The canvas cannot set figures tabular, a stand-in is not as wide, and its own font can land a point off: such a text
  // is spaced to the whole point the page's width reaches. Further off in its own font is a difference to report.
  const spare = (tree.rw ?? Math.ceil(width - 0.01)) - text.width;
  const spaced = tree.tn || standsIn || Math.abs(spare) <= 1;
  if (text.characters && lines === 1 && spaced) text.letterSpacing = { unit: 'PIXELS', value: text.letterSpacing.value + spare / text.characters.length };
}

export function artist(kit: Kit): { draw: Draw; drawn: Drawn } {
  const drawn: Drawn = { texts: [], uneven: [] };
  function drawIcon(tree: Tree, place: number, variant: string): CanvasNode {
    const icon = kit.icons[place] ?? '<svg/>';
    const node = figma.createNodeFromSvg(typeof icon === 'string' ? icon : icon[0]);
    if (typeof icon !== 'string' && !kit.bindIcon?.(node, icon[1])) drawn.uneven.push(`${variant}/${tree.n ?? 'icon'}`);
    node.name = tree.n ?? 'icon';
    return node;
  }

  function drawText(tree: Tree, characters: string, [size, weight]: NonNullable<Tree['fs']>, variant: string): CanvasNode {
    const [, , width, height] = tree.b;
    const lines = tree.ln ?? 1;
    const text = figma.createText();
    text.fontName = kit.fonts.loaded.get(face(tree.ff, weight)) ?? { family: kit.font, style: 'Regular' };
    const standsIn = tree.ff !== undefined && text.fontName.family !== tree.ff;
    text.fontSize = size;
    text.letterSpacing = { unit: 'PIXELS', value: tracking(text.fontName.family, size) + (tree.ls ?? 0) };
    text.characters = characters;
    text.lineHeight = { unit: 'PIXELS', value: pitchOf(tree) ?? Math.round(height / lines) };
    text.fills = tree.f !== undefined ? [kit.pens.ink(tree.f)] : [];
    text.name = tree.n ?? characters;
    if (tree.a && lines > 1) text.textAlignHorizontal = tree.a === 'c' ? 'CENTER' : 'RIGHT';
    if (tree.cu) text.textTruncation = 'ENDING';
    sizeText(text, tree, standsIn);
    drawn.texts.push({ variant, text: characters, web: width, figma: Math.round(text.width * 100) / 100 });
    return text;
  }

  function drawBox(tree: Tree, variant: string): CanvasNode {
    const [x, y] = tree.b;
    const frame = figma.createFrame();
    frame.name = tree.n ?? 'box';
    paintFrame(frame, tree, kit.pens);
    const picture = tree.i !== undefined ? kit.picture?.(tree.i) : undefined;
    if (picture) frame.fills = [...frame.fills, picture];
    for (const child of tree.k ?? []) draw(child, frame, x, y, variant);
    return frame;
  }

  function draw(tree: Tree, parent: Parent, originX: number, originY: number, variant: string): void {
    const [x, y, width] = tree.b;
    const node = tree.v !== undefined ? drawIcon(tree, tree.v, variant)
      : tree.tx !== undefined && tree.fs ? drawText(tree, tree.tx, tree.fs, variant) : drawBox(tree, variant);
    parent.appendChild(node);
    const spare = tree.tx !== undefined ? width - node.width : 0;
    node.x = x - originX + (tree.a === 'c' ? spare / 2 : tree.a === 'r' ? spare : 0);
    // A text on a taller line than its glyphs is a taller box, with the glyphs in its middle.
    const pitch = pitchOf(tree);
    const rise = pitch && !tree.bx && !tree.cu ? ((tree.ln ?? 1) * pitch - tree.b[3]) / 2 : 0;
    node.y = y - originY - rise;
    const pins = tree.p ?? 'll';
    node.constraints = { horizontal: PINS[pins[0] ?? 'l'] ?? 'MIN', vertical: PINS[pins[1] ?? 'l'] ?? 'MIN' };
  }

  return { draw, drawn };
}
