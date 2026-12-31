// The Figma half of the library generator: draws packed layer trees (`wf figma script`) as component sets, one variant
// per showcase state. A set or variant that exists is redrawn in place, so its instances keep pointing at it.

type Colour = string | [string, number];
// A number is a place in the data's `colours`: a dark and light pair, painted through its Scheme variable.
type Ink = Colour | number;
type Side = 0 | [number, Ink];

interface Tree {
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
  o?: number;
  c?: 1;
  // A flex box as auto-layout: [h | v, gap, padding (one number or top, right, bottom, left), justify, align, hugs].
  l?: [string, number, number | number[], string, string, string?];
  // Inside an auto-layout: which way the box fills it (`f-`, `-f`, `ff`), or `ab` where it stands out of the flow.
  z?: string;
  ab?: 1;
  k?: Tree[];
}

interface LibraryData {
  page: string;
  font: string;
  skin: string;
  colours?: [string, Colour, Colour][];
  // Device pixels a point of the captures: an auto-layout is kept where every box stays on its pixels.
  dpr?: number;
  icons: (string | [string, Record<string, number>])[];
  // A variant marked `bind` is in the file as captured: its tree holds paints only, and only they are set.
  // A variant marked `arrange` is in the file too: its tree holds layouts only, and only its auto-layout is switched on.
  sets: { name: string; backdrop: Ink | null; variants: { name: string; tree: Tree; bind?: 1; arrange?: 1 }[] }[];
}

interface Paint {
  type: 'SOLID';
  visible?: boolean;
  color: { r: number; g: number; b: number };
  opacity: number;
  boundVariables?: { color?: unknown };
}

interface Effect {
  type: 'INNER_SHADOW' | 'DROP_SHADOW';
  color: { r: number; g: number; b: number; a: number };
  offset: { x: number; y: number };
  radius: number;
  spread: number;
  visible: boolean;
  blendMode: 'NORMAL';
}

interface Variable {
  id: string;
  name: string;
  variableCollectionId: string;
  setValueForMode(mode: string, value: unknown): void;
}

interface Collection {
  id: string;
  name: string;
  modes: { modeId: string; name: string }[];
  addMode(name: string): string;
  renameMode(mode: string, name: string): void;
}

interface FontName {
  family: string;
  style: string;
}

interface CanvasNode {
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

interface Parent {
  children: readonly CanvasNode[];
  appendChild(node: CanvasNode): void;
}

interface Frame extends Omit<CanvasNode, 'children'>, Parent {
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
  resize(width: number, height: number): void;
}

interface Text extends CanvasNode {
  fontName: FontName;
  fontSize: number;
  characters: string;
  lineHeight: { unit: 'PIXELS'; value: number };
  letterSpacing: { unit: 'PIXELS'; value: number };
  fills: Paint[];
  textAutoResize: string;
  textTruncation: 'DISABLED' | 'ENDING';
  resize(width: number, height: number): void;
}

interface Page extends Parent {
  id: string;
  name: string;
}

interface Figma {
  root: { children: readonly Page[] };
  variables: {
    getLocalVariableCollectionsAsync(): Promise<Collection[]>;
    getLocalVariablesAsync(): Promise<Variable[]>;
    createVariableCollection(name: string): Collection;
    createVariable(name: string, collection: Collection, type: 'COLOR' | 'STRING'): Variable;
    setBoundVariableForPaint(paint: Paint, field: 'color', variable: Variable): Paint;
    setBoundVariableForEffect(effect: Effect, field: 'color', variable: Variable): Effect;
    createVariableAlias(variable: Variable): unknown;
  };
  createPage(): Page;
  setCurrentPageAsync(page: Page): Promise<void>;
  loadFontAsync(font: FontName): Promise<void>;
  createFrame(): Frame;
  createComponent(): Frame;
  createText(): Text;
  createNodeFromSvg(svg: string): Frame;
  combineAsVariants(nodes: Frame[], parent: Page): Frame;
}

interface TextFit {
  variant: string;
  text: string;
  web: number;
  figma: number;
}

interface Built {
  page: string;
  sets: { name: string; id: string; created: boolean; variants: { name: string; id: string; created: boolean; width: number; height: number }[] }[];
  texts: TextFit[];
  // Families this canvas could not load, each with the family its text is set in instead.
  standIns: Record<string, string>;
  unbound: string[];
  // Shapes whose fill and stroke are fainter than their colours by different amounts: they stay as drawn, unbound.
  uneven: string[];
  // Frames now auto-laid-out, the frames that stay placed because a box left its device pixels (with how far a box
  // moved), the variants whose layers are not the tree's, and the farthest a box of a kept auto-layout moved.
  arranged: { frames: number; placed: string[]; unlike: string[]; off: number };
}

declare const figma: Figma;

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
const ALONG: Record<string, string> = { l: 'MIN', c: 'CENTER', r: 'MAX', b: 'SPACE_BETWEEN' };
const ACROSS: Record<string, string> = { l: 'MIN', c: 'CENTER', r: 'MAX', b: 'BASELINE' };
const SET_GAP = 64;
const SKINS = 'Skin';
const SCHEMES = 'Scheme';
const SET_WIDTH = 1248;

function paint(colour: Colour): Paint {
  const [hex, alpha] = typeof colour === 'string' ? [colour, 1] : colour;
  const n = Number.parseInt(hex.slice(1), 16);
  return { type: 'SOLID', color: { r: ((n >> 16) & 255) / 255, g: ((n >> 8) & 255) / 255, b: (n & 255) / 255 }, opacity: alpha };
}

// A pair's variable in the Scheme collection, `<skin>/<name>`, holds its dark colour in the Dark mode and its light one
// in the Light mode, alpha included: what is painted with it follows the mode it stands in.
async function schemeColours(skin: string, colours: [string, Colour, Colour][]): Promise<Variable[]> {
  if (!colours.length) return [];
  const found = (await figma.variables.getLocalVariableCollectionsAsync()).find((one) => one.name === SCHEMES);
  const collection = found ?? figma.variables.createVariableCollection(SCHEMES);
  if (!found) collection.renameMode(collection.modes[0].modeId, 'Dark');
  const modes = ['Dark', 'Light'].map((name) => collection.modes.find((one) => one.name === name)?.modeId ?? collection.addMode(name));
  const held = (await figma.variables.getLocalVariablesAsync()).filter((one) => one.variableCollectionId === collection.id);
  return colours.map(([name, ...values]) => {
    const variable = held.find((one) => one.name === `${skin}/${name}`) ?? figma.variables.createVariable(`${skin}/${name}`, collection, 'COLOR');
    values.forEach((value, at) => {
      const { color, opacity } = paint(value);
      variable.setValueForMode(modes[at], { ...color, a: opacity });
    });
    return variable;
  });
}

function hex({ r, g, b }: Paint['color']): string {
  return `#${[r, g, b].map((part) => Math.round(part * 255).toString(16).padStart(2, '0')).join('')}`;
}

// The Skin collection has a mode per skin, holding its name and the backdrop its states were captured on: a set, like
// a screen, shows the backdrop of the mode it stands in. Null where the file allows no further mode.
async function skinBackdrop(skin: string, backdrop: Colour, pair: Variable | undefined): Promise<Variable | null> {
  const found = (await figma.variables.getLocalVariableCollectionsAsync()).find((one) => one.name === SKINS);
  const collection = found ?? figma.variables.createVariableCollection(SKINS);
  if (!found) collection.renameMode(collection.modes[0].modeId, skin);
  let mode = collection.modes.find((one) => one.name === skin)?.modeId;
  try {
    mode ??= collection.addMode(skin);
  } catch {
    return null;
  }
  const held = (await figma.variables.getLocalVariablesAsync()).filter((one) => one.variableCollectionId === collection.id);
  const named = (name: string, type: 'COLOR' | 'STRING') => held.find((one) => one.name === name) ?? figma.variables.createVariable(name, collection, type);
  named('skin', 'STRING').setValueForMode(mode, skin);
  const { color, opacity } = paint(backdrop);
  const variable = named('backdrop', 'COLOR');
  variable.setValueForMode(mode, pair ? figma.variables.createVariableAlias(pair) : { ...color, a: opacity });
  return variable;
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

interface Fonts {
  loaded: Map<string, FontName>;
  standIns: Record<string, string>;
}

async function loadFonts(data: LibraryData): Promise<Fonts> {
  const used = new Map<string, [string | undefined, number]>();
  for (const set of data.sets) for (const variant of set.variants) faces(variant.tree, used);
  const fonts: Fonts = { loaded: new Map(), standIns: {} };
  for (const [key, [named, weight]] of used) {
    const family = named ?? data.font;
    const other = STAND_INS[family];
    const own = await loadFace(family, weight);
    const font = own ?? (other ? await loadFace(other, weight) : undefined);
    if (!font) throw new Error(`the font ${family} has no style for weight ${weight} that this file can load`);
    if (!own && other) fonts.standIns[family] = other;
    fonts.loaded.set(key, font);
  }
  return fonts;
}

function sidesOf(tree: Tree): Side[] {
  const border = tree.s ?? 0;
  return Array.isArray(border) && border.length === 4 ? (border as Side[]) : [border as Side, border as Side, border as Side, border as Side];
}

type Inks = { ink: (colour: Ink) => Paint; shade: (colour: Ink, lengths: number[], inside: boolean) => Effect };
// The way into a box from its top, right, bottom and left side.
const INWARD = [[0, 1], [-1, 0], [0, -1], [1, 0]];

// One stroke has one colour: a side in another colour is an inner shadow as deep as the side is wide, which shows on a fill.
function paintBorder(node: Frame, tree: Tree, { ink, shade }: Inks): void {
  const sides = sidesOf(tree);
  const first = sides.find((side): side is [number, Ink] => side !== 0);
  const apart = (side: Side): side is [number, Ink] => side !== 0 && JSON.stringify(side[1]) !== JSON.stringify(first?.[1]);
  node.strokes = first ? [ink(first[1])] : [];
  node.strokeAlign = 'INSIDE';
  [node.strokeTopWeight, node.strokeRightWeight, node.strokeBottomWeight, node.strokeLeftWeight] = sides.map((side) => (side === 0 || apart(side) ? 0 : side[0]));
  const edges = sides.flatMap((side, at) => (apart(side) ? [shade(side[1], [INWARD[at][0] * side[0], INWARD[at][1] * side[0], 0, 0], true)] : []));
  node.effects = [...edges, ...(tree.e ?? []).map(([x, y, blur, spread, colour, inside]) => shade(colour, [x, y, blur, spread], inside === 1))];
}

function paintFrame(node: Frame, tree: Tree, inks: Inks): void {
  const [, , width, height] = tree.b;
  node.resize(Math.max(width, 0.01), Math.max(height, 0.01));
  node.fills = tree.f !== undefined ? [inks.ink(tree.f)] : [];
  node.clipsContent = tree.c === 1;
  const radii = typeof tree.r === 'number' ? [tree.r, tree.r, tree.r, tree.r] : (tree.r ?? [0, 0, 0, 0]);
  [node.topLeftRadius, node.topRightRadius, node.bottomRightRadius, node.bottomLeftRadius] = radii;
  paintBorder(node, tree, inks);
  node.opacity = tree.o ?? 1;
}

type Spot = Pick<CanvasNode, 'x' | 'y' | 'width' | 'height' | 'constraints'>;
const spot = (node: CanvasNode): Spot => ({ x: node.x, y: node.y, width: node.width, height: node.height, constraints: node.constraints });
// A frame placed by pins that hugs for a moment keeps its middle, so it is put back where it was drawn.
function back(node: CanvasNode, was: Spot): void {
  const placed = (node.parent?.layoutMode ?? 'NONE') === 'NONE' || node.layoutPositioning === 'ABSOLUTE';
  if (placed && moved(spot(node), was) > 0) [node.x, node.y, node.constraints] = [was.x, was.y, was.constraints];
}
const moved = (now: Spot, was: Spot) => Math.max(Math.abs(now.x - was.x), Math.abs(now.y - was.y), Math.abs(now.width - was.width), Math.abs(now.height - was.height));

type Run = { report: Built['arranged']; root: CanvasNode; dpr: number };

// The device pixels the edges of a box and of every box in it fall on, from the variant's corner: what a picture shows.
function pixels(node: CanvasNode, run: Run): string {
  const [from, at] = [run.root.absoluteBoundingBox, node.absoluteBoundingBox];
  const edges = [at.x - from.x, at.y - from.y, at.x - from.x + at.width, at.y - from.y + at.height].map((edge) => Math.round(edge * run.dpr));
  return [edges.join(), ...(node.children ?? []).map((kid) => pixels(kid, run))].join(';');
}

// Switches auto-layout on, innermost frames first, and keeps it only where the canvas leaves every box on the device
// pixels it was drawn on: what the page's layout held that the capture does not (a margin, a spacer) moves a box.
function arrange(node: CanvasNode, tree: Tree, path: string, run: Run): void {
  const [layers, drawn] = [tree.k, node.children];
  if (!layers || !drawn) return;
  if (layers.length !== drawn.length) {
    run.report.unlike.push(path);
    return;
  }
  layers.forEach((layer, at) => arrange(drawn[at], layer, `${path}/${drawn[at].name}`, run));
  if (!tree.l) return;
  const frame = node as Frame;
  const [mode, gap, padding, justify, align, hugs = ''] = tree.l;
  const [own, kids, before] = [spot(frame), drawn.map(spot), pixels(frame, run)];
  let off = 0;
  // Hugging first; where that takes a box off its pixels, the same layout at the size it was drawn.
  for (const hug of hugs ? [hugs, ''] : ['']) {
    frame.layoutMode = mode === 'h' ? 'HORIZONTAL' : 'VERTICAL';
    frame.primaryAxisSizingMode = frame.counterAxisSizingMode = 'FIXED';
    frame.resize(own.width, own.height);
    frame.strokesIncludedInLayout = true;
    frame.itemSpacing = gap;
    [frame.paddingTop, frame.paddingRight, frame.paddingBottom, frame.paddingLeft] = typeof padding === 'number' ? [padding, padding, padding, padding] : padding;
    frame.primaryAxisAlignItems = ALONG[justify] ?? 'MIN';
    frame.counterAxisAlignItems = ACROSS[align] ?? 'MIN';
    layers.forEach((layer, at) => {
      const kid = drawn[at];
      if (layer.ab) {
        kid.layoutPositioning = 'ABSOLUTE';
        [kid.x, kid.y, kid.constraints] = [kids[at].x, kids[at].y, kids[at].constraints];
      } else {
        if (layer.z?.[0] === 'f') kid.layoutSizingHorizontal = 'FILL';
        if (layer.z?.[1] === 'f') kid.layoutSizingVertical = 'FILL';
      }
    });
    if (hug.includes('p')) frame.primaryAxisSizingMode = 'AUTO';
    if (hug.includes('c')) frame.counterAxisSizingMode = 'AUTO';
    back(frame, own);
    off = Math.round(Math.max(moved(spot(frame), own), ...drawn.map((kid, at) => moved(spot(kid), kids[at]))) * 100) / 100;
    if (pixels(frame, run) === before) {
      run.report.frames += 1;
      run.report.off = Math.max(run.report.off, off);
      return;
    }
    frame.layoutMode = 'NONE';
    frame.resize(own.width, own.height);
    back(frame, own);
    drawn.forEach((kid, at) => {
      if (Math.abs(kid.width - kids[at].width) + Math.abs(kid.height - kids[at].height) > 0.01) (kid as Frame).resize(kids[at].width, kids[at].height);
      [kid.x, kid.y, kid.constraints] = [kids[at].x, kids[at].y, kids[at].constraints];
    });
  }
  run.report.placed.push(`${path} ${off}`);
}

export async function buildLibrary(data: LibraryData): Promise<Built> {
  const fonts = await loadFonts(data);
  let page = figma.root.children.find((candidate) => candidate.name === data.page);
  if (!page) {
    page = figma.createPage();
    page.name = data.page;
  }
  await figma.setCurrentPageAsync(page);
  const texts: TextFit[] = [];
  const pairs = data.colours ?? [];
  const scheme = await schemeColours(data.skin, pairs);
  const dark = (colour: Ink): Colour => (typeof colour === 'number' ? pairs[colour][1] : colour);
  // The canvas draws a bound paint at its variable's alpha in the mode it stands in, whatever opacity it was given.
  const ink = (colour: Ink): Paint => (typeof colour === 'number' ? figma.variables.setBoundVariableForPaint(paint(pairs[colour][1]), 'color', scheme[colour]) : paint(colour));
  const shade = (colour: Ink, [x, y, radius, spread]: number[], inside: boolean): Effect => {
    const { color, opacity } = paint(dark(colour));
    const effect: Effect = { type: inside ? 'INNER_SHADOW' : 'DROP_SHADOW', color: { ...color, a: opacity }, offset: { x, y }, radius, spread, visible: true, blendMode: 'NORMAL' };
    return typeof colour === 'number' ? figma.variables.setBoundVariableForEffect(effect, 'color', scheme[colour]) : effect;
  };
  const pens: Inks = { ink, shade };
  // A shape fainter than its colour is faded as a layer, since its bound paints follow their variables' alpha: false
  // where its fill and stroke are faint by different amounts, which no layer can be.
  function bindIcon(node: CanvasNode, inks: Record<string, number>): boolean {
    // The frame the canvas makes around an icon holds a white fill that is switched off: it stays off.
    const colourOf = (one: Paint): number | undefined => (one.type === 'SOLID' && one.visible !== false ? inks[hex(one.color)] : undefined);
    const strength = (one: Paint, colour: number): number => {
      const alpha = paint(dark(colour)).opacity;
      return one.boundVariables?.color || alpha === 0 ? 1 : Math.round(Math.min(1, (one.opacity ?? 1) / alpha) * 1000) / 1000;
    };
    const kinds = (['fills', 'strokes'] as const).filter((key) => Array.isArray(node[key]));
    const strengths = new Set<number>();
    for (const key of kinds) {
      for (const one of node[key] as Paint[]) {
        const colour = colourOf(one);
        if (colour !== undefined) strengths.add(strength(one, colour));
      }
    }
    const even = strengths.size <= 1;
    if (even) {
      for (const key of kinds) {
        node[key] = (node[key] as Paint[]).map((one) => {
          const colour = colourOf(one);
          return colour === undefined ? one : ink(colour);
        });
      }
      for (const faint of strengths) node.opacity = (node.opacity ?? 1) * faint;
    }
    return (node.children ?? []).map((child) => bindIcon(child, inks)).every(Boolean) && even;
  }
  // Sets the paints of a variant that is already drawn, layer for layer; false where its layers are not the tree's.
  function rebind(node: CanvasNode, tree: Tree): boolean {
    if (tree.v !== undefined) {
      const icon = data.icons[tree.v];
      return !icon || typeof icon === 'string' || bindIcon(node, icon[1]);
    }
    if (tree.f !== undefined) node.fills = [ink(tree.f)];
    if (tree.s !== undefined || tree.e !== undefined) paintBorder(node as Frame, tree, pens);
    const [layers, drawn] = [tree.k ?? [], node.children ?? []];
    return layers.length === drawn.length && layers.every((layer, at) => rebind(drawn[at], layer));
  }

  function drawIcon(tree: Tree, place: number, variant: string): CanvasNode {
    const icon = data.icons[place] ?? '<svg/>';
    const node = figma.createNodeFromSvg(typeof icon === 'string' ? icon : icon[0]);
    if (typeof icon !== 'string' && !bindIcon(node, icon[1])) built.uneven.push(`${variant}/${tree.n ?? 'icon'}`);
    node.name = tree.n ?? 'icon';
    return node;
  }

  function drawText(tree: Tree, characters: string, [size, weight]: NonNullable<Tree['fs']>, variant: string): CanvasNode {
    const [, , width, height] = tree.b;
    const lines = tree.ln ?? 1;
    const text = figma.createText();
    text.fontName = fonts.loaded.get(face(tree.ff, weight)) ?? { family: data.font, style: 'Regular' };
    const standsIn = tree.ff !== undefined && text.fontName.family !== tree.ff;
    text.fontSize = size;
    text.letterSpacing = { unit: 'PIXELS', value: tracking(text.fontName.family, size) + (tree.ls ?? 0) };
    text.characters = characters;
    text.lineHeight = { unit: 'PIXELS', value: height / lines };
    text.fills = tree.f !== undefined ? [ink(tree.f)] : [];
    text.name = tree.n ?? characters;
    // A field's text keeps the field's box whatever its words need; wrapped text keeps its width and grows down.
    text.textAutoResize = tree.bx || tree.cu ? 'NONE' : lines > 1 ? 'HEIGHT' : 'WIDTH_AND_HEIGHT';
    if (tree.cu) text.textTruncation = 'ENDING';
    // The canvas cannot set figures tabular, a stand-in is not as wide, and its own font can land a point off: such a text
    // is spaced to the whole point the page's width reaches. Further off in its own font is a difference to report.
    const reach = tree.rw ?? Math.ceil(width - 0.01);
    if (text.textAutoResize !== 'WIDTH_AND_HEIGHT') text.resize(width, height);
    else if (characters && (tree.tn || standsIn || Math.abs(reach - text.width) <= 1)) text.letterSpacing = { unit: 'PIXELS', value: text.letterSpacing.value + (reach - text.width) / characters.length };
    texts.push({ variant, text: characters, web: width, figma: Math.round(text.width * 100) / 100 });
    return text;
  }

  function drawBox(tree: Tree, variant: string): CanvasNode {
    const [x, y] = tree.b;
    const frame = figma.createFrame();
    frame.name = tree.n ?? 'box';
    paintFrame(frame, tree, pens);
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
    node.y = y - originY;
    const pins = tree.p ?? 'll';
    node.constraints = { horizontal: PINS[pins[0] ?? 'l'] ?? 'MIN', vertical: PINS[pins[1] ?? 'l'] ?? 'MIN' };
  }

  const backdrop = data.sets.find((set) => set.backdrop !== null)?.backdrop ?? null;
  const onSkin = backdrop !== null ? await skinBackdrop(data.skin, dark(backdrop), typeof backdrop === 'number' ? scheme[backdrop] : undefined) : null;
  const built: Built = { page: page.id, sets: [], texts, standIns: fonts.standIns, unbound: [], uneven: [], arranged: { frames: 0, placed: [], unlike: [], off: 0 } };
  const stack = (page.children.filter((node) => node.type === 'COMPONENT_SET') as Frame[]).sort((a, b) => a.y - b.y);
  // Brings one variant up to date; undefined where it was only to be changed and could not be.
  function drawVariant(variant: LibraryData['sets'][number]['variants'][number], kept: Frame | undefined, path: string): Frame | undefined {
    const run = (root: Frame) => ({ report: built.arranged, root, dpr: data.dpr ?? 1 });
    if (variant.bind) {
      if (kept && rebind(kept, variant.tree)) return kept;
      built.unbound.push(path);
      return undefined;
    }
    if (variant.arrange) {
      if (kept) arrange(kept, variant.tree, path, run(kept));
      else built.arranged.unlike.push(path);
      return kept;
    }
    const component = kept ?? figma.createComponent();
    for (const child of [...component.children]) child.remove();
    component.name = variant.name;
    // A variant redrawn in place may be an auto-layout from its last run: its boxes are placed first, as drawn.
    component.layoutMode = 'NONE';
    paintFrame(component, variant.tree, pens);
    for (const child of variant.tree.k ?? []) draw(child, component, variant.tree.b[0], variant.tree.b[1], path);
    arrange(component, variant.tree, path, run(component));
    return component;
  }
  function layOut(set: Frame, colour: Ink | null): void {
    const fill = colour !== null ? paint(dark(colour)) : null;
    set.fills = fill ? [onSkin ? figma.variables.setBoundVariableForPaint(fill, 'color', onSkin) : fill] : [];
    set.layoutMode = 'HORIZONTAL';
    set.layoutWrap = 'WRAP';
    set.itemSpacing = set.counterAxisSpacing = 24;
    set.paddingLeft = set.paddingRight = set.paddingTop = set.paddingBottom = 24;
    set.primaryAxisSizingMode = 'FIXED';
    set.counterAxisSizingMode = 'AUTO';
    const row = set.children.reduce((sum, node) => sum + node.width + 24, 24);
    set.resize(Math.min(row, SET_WIDTH), set.height);
  }
  // A set stands on the page, or in the section `wf design structure` gave its component.
  const held = [...page.children, ...page.children.filter((node) => node.type === 'SECTION').flatMap((section) => (section as Frame).children)];
  for (const spec of data.sets) {
    const found = held.find((node) => node.type === 'COMPONENT_SET' && node.name === spec.name) as Frame | undefined;
    const fresh: Frame[] = [];
    const report: Built['sets'][number]['variants'] = [];
    for (const variant of spec.variants) {
      const kept = found?.children.find((node) => node.name === variant.name) as Frame | undefined;
      const drawn = drawVariant(variant, kept, `${spec.name}/${variant.name}`);
      if (!drawn) continue;
      if (!kept) fresh.push(drawn);
      report.push({ name: variant.name, id: drawn.id, created: !kept, width: drawn.width, height: drawn.height });
    }
    let set = found;
    if (!set && !fresh.length) continue;
    if (set) {
      for (const component of fresh) set.appendChild(component);
    } else {
      for (const component of fresh) page.appendChild(component);
      set = figma.combineAsVariants(fresh, page);
      set.name = spec.name;
      stack.push(set);
    }
    built.sets.push({ name: spec.name, id: set.id, created: !found, variants: report });
    if (!spec.variants.every((variant) => variant.arrange)) layOut(set, spec.backdrop);
  }
  let top = 0;
  for (const set of stack) {
    set.x = 0;
    set.y = top;
    top += set.height + SET_GAP;
  }
  return built;
}
