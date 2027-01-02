// The Figma half of the library generator: draws packed layer trees (`wf figma script`) as component sets, one variant
// per showcase state. A set or variant that exists is redrawn in place, so its instances keep pointing at it.

import { artist, loadFonts, paint, paintBorder, paintFrame } from './layers.mts';
import type { CanvasNode, Colour, Effect, FontName, Frame, Icon, Ink, Inks, Page, Paint, Text, TextFit, Tree, Variable } from './layers.mts';

interface LibraryData {
  page: string;
  font: string;
  skin: string;
  colours?: [string, Colour, Colour][];
  // Device pixels a point of the captures: an auto-layout is kept where every box stays on its pixels.
  dpr?: number;
  icons: Icon[];
  // A variant marked `bind` is in the file as captured: its tree holds paints only, and only they are set.
  // A variant marked `arrange` is in the file too: its tree holds layouts only, and only its auto-layout is switched on.
  sets: { name: string; backdrop: Ink | null; variants: { name: string; tree: Tree; bind?: 1; arrange?: 1 }[] }[];
}

interface Collection {
  id: string;
  name: string;
  modes: { modeId: string; name: string }[];
  addMode(name: string): string;
  renameMode(mode: string, name: string): void;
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

interface Built {
  page: string;
  sets: { name: string; id: string; created: boolean; variants: { name: string; id: string; created: boolean; width: number; height: number }[] }[];
  texts: TextFit[];
  // Families this canvas could not load, each with the family its text is set in instead.
  standIns: Record<string, string>;
  unbound: string[];
  // Shapes whose fill and stroke are fainter than their colours by different amounts: they stay as drawn, unbound.
  uneven: string[];
  // Variants holding a text that cannot grow its box without moving what was drawn.
  stiff: string[];
  // Frames now auto-laid-out, the frames that stay placed because a box left its device pixels (with how far a box
  // moved), the variants whose layers are not the tree's, and the farthest a box of a kept auto-layout moved.
  arranged: { frames: number; placed: string[]; unlike: string[]; off: number };
}

declare const figma: Figma;

const ALONG: Record<string, string> = { l: 'MIN', c: 'CENTER', r: 'MAX', b: 'SPACE_BETWEEN' };
const ACROSS: Record<string, string> = { l: 'MIN', c: 'CENTER', r: 'MAX', b: 'BASELINE' };
const SET_GAP = 64;
const SKINS = 'Skin';
const SCHEMES = 'Scheme';
const SET_WIDTH = 1248;
// The test id a showcase state gives the box that takes an instance's own content.
const SLOT = 'DsSlot';
// The same for a box that keeps its size whatever it is given: an icon's.
const ICON_SLOT = 'DsIconSlot';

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

// A placed box holding one thing becomes a column around it, its room as padding. False where it stands outside.
function stand(frame: Frame, kid: CanvasNode, filled: boolean): boolean {
  // An inline box is shorter than the line of text it holds: it takes the line's room, and the text stays put.
  const over = -kid.y;
  if (kid.type === 'TEXT' && over > 1 && Math.abs(kid.height - frame.height - 2 * over) <= 1 && frame.parent?.layoutMode === 'NONE') {
    frame.resize(frame.width, kid.height);
    [frame.y, kid.y] = [frame.y - over, 0];
  }
  const [top, left] = [kid.y, kid.x];
  const [bottom, right] = [frame.height - top - kid.height, frame.width - left - kid.width];
  // A line box a fraction of a point taller than its frame is the canvas rounding the line up.
  if (Math.min(top, left, bottom) < -1) return false;
  frame.layoutMode = 'VERTICAL';
  frame.itemSpacing = 0;
  [frame.paddingTop, frame.paddingRight, frame.paddingBottom, frame.paddingLeft] = [top, right, bottom, left].map((side) => Math.max(0, side));
  // Centred only where both sides are the same, so that centring moves nothing.
  frame.counterAxisAlignItems = !filled && Math.abs(left - right) < 0.4 ? 'CENTER' : 'MIN';
  return true;
}

// Sizes a chain of boxes, innermost first, to the one text they hold: every box hugs it both ways, or, filled, keeps its
// width and grows down. False, with all put back, where that moves the text off the device pixels it was drawn on.
function grow(nodes: CanvasNode[], filled: boolean, run: Run): boolean {
  const text = nodes[nodes.length - 1] as Text;
  const frames = nodes.slice(0, -1) as Frame[];
  const spots = nodes.map(spot);
  const modes = frames.map((frame) => frame.layoutMode);
  const inked = frames.map((frame) => frame.strokesIncludedInLayout);
  const sizes = frames.map((frame) => [frame.primaryAxisSizingMode, frame.counterAxisSizingMode]);
  const across = nodes.map((node) => node.layoutSizingHorizontal);
  const resizing = text.textAutoResize;
  const seen = () => {
    const [from, at] = [run.root.absoluteBoundingBox, text.absoluteBoundingBox];
    return [at.x - from.x, at.y - from.y, at.height, ...(filled ? [] : [at.width])].map((edge) => Math.round(edge * run.dpr));
  };
  const before = seen();
  let fits = true;
  for (let at = frames.length - 1; at >= 0; at -= 1) {
    const [frame, kid] = [frames[at], nodes[at + 1]];
    fits = frame.layoutMode !== 'NONE' || stand(frame, kid, filled);
    if (!fits) break;
    const down = frame.layoutMode === 'VERTICAL';
    const { width, height } = frame;
    // The paddings hold the border already, so a hugging box that counted the stroke too would be wider than drawn.
    frame.strokesIncludedInLayout = false;
    if (down || !filled) frame.primaryAxisSizingMode = 'AUTO';
    if (!down || !filled) frame.counterAxisSizingMode = 'AUTO';
    // A box drawn larger than its text keeps that size until the text outgrows it.
    if (frame.width < width - 0.01) frame.minWidth = width;
    if (frame.height < height - 0.01) frame.minHeight = height;
    // A box that still fills a hugging one would hold it at its drawn width.
    if (filled && kid.type === 'TEXT') text.textAutoResize = 'HEIGHT';
    // A pill as wide as its box stretches with it, so an instance made full width keeps its label in the middle.
    kid.layoutSizingHorizontal = filled || (kid.type === 'FRAME' && width - kid.width < 0.4) ? 'FILL' : 'HUG';
  }
  // A point is let go: a hugging box takes whole paddings, and the canvas makes a text box whole points.
  if (fits && seen().every((edge, at) => Math.abs(edge - before[at]) <= run.dpr)) return true;
  frames.forEach((frame, at) => {
    frame.minWidth = frame.minHeight = null;
    frame.layoutMode = modes[at];
    if (modes[at] === 'NONE') return;
    frame.strokesIncludedInLayout = inked[at];
    [frame.primaryAxisSizingMode, frame.counterAxisSizingMode] = sizes[at];
  });
  if (resizing) text.textAutoResize = resizing;
  nodes.forEach((node, at) => {
    const was = spots[at];
    const under = at > 0 && modes[at - 1] !== 'NONE' ? across[at] : undefined;
    if (under) node.layoutSizingHorizontal = under;
    if (node.type !== 'TEXT' || resizing !== 'WIDTH_AND_HEIGHT') (node as Frame).resize(was.width, was.height);
    [node.x, node.y, node.constraints] = [was.x, was.y, was.constraints];
  });
  return false;
}

// A label whose boxes cannot follow its words is spread across the outermost, so other words stay in its middle.
function centre(nodes: CanvasNode[]): void {
  const text = nodes[nodes.length - 1] as Text;
  text.textAutoResize = 'HEIGHT';
  text.textAlignHorizontal = 'CENTER';
  nodes.slice(1).forEach((node, at) => {
    const parent = nodes[at] as Frame;
    if (parent.layoutMode !== 'NONE') {
      node.layoutSizingHorizontal = 'FILL';
      return;
    }
    (node as Frame).resize(parent.width, node.height);
    node.x = 0;
    // So that it stays across a box an instance makes wider.
    node.constraints = { ...node.constraints, horizontal: 'STRETCH' };
  });
}

// Lets each box that holds only one text, however deep, take that text's size, so a text changed in an instance is shown
// whole: a centred label widens its boxes, other text keeps their width and grows them down where that moves nothing.
function flow(root: Frame, run: Run): boolean {
  const chain = (node: CanvasNode): CanvasNode[] | undefined => {
    if (node.type === 'TEXT') return [node];
    const kids = node.type === 'SLOT' ? [] : (node.children ?? []);
    const below = kids.length === 1 ? chain(kids[0]) : undefined;
    return below && [node, ...below];
  };
  const chains = (node: CanvasNode): CanvasNode[][] => {
    if (node.type === 'SLOT') return [];
    const found = chain(node);
    return found ? (found.length > 1 ? [found] : []) : (node.children ?? []).flatMap(chains);
  };
  let grown = true;
  for (const nodes of chains(root)) {
    const text = nodes[nodes.length - 1] as Text;
    if (text.textAutoResize === 'NONE') continue;
    const line = text.textAutoResize === 'WIDTH_AND_HEIGHT';
    const centred = nodes.slice(1).some((node, at) => {
      const right = nodes[at].width - node.x - node.width;
      return node.x > 1.5 && Math.abs(node.x - right) <= 1.5;
    });
    const label = line && centred;
    // A line deeper in a busier box (a header's title) keeps to one line: its box is no wider than the words were.
    const fills = !label && (!line || nodes[0] === root);
    if ((fills && grow(nodes, true, run)) || (line && grow(nodes, false, run))) continue;
    grown = false;
    if (label) centre(nodes);
  }
  return grown;
}

// The box the showcase marked becomes a slot, and every box around it grows with what an instance puts in it.
function openSlots(component: Frame, run: Run): boolean {
  let grown = true;
  const marked = component.findAll((node) => (node.name === SLOT || node.name === ICON_SLOT) && node.type === 'FRAME') as Frame[];
  // The one icon a variant draws is a slot too, marked or not: a button a skin draws has no box the showcase could mark.
  const icons = component.findAll((node) => node.name === 'icon' && node.type === 'FRAME') as Frame[];
  for (const box of !marked.length && icons.length === 1 ? icons : marked) {
    const parent = box.parent as unknown as Frame;
    const icon = box.name !== SLOT;
    const slot = component.createSlot(icon ? 'Icon' : 'Content');
    slot.name = icon ? 'Icon' : 'Content';
    // An icon's slot stands in for its frame: the fill the canvas switched off and its pins stay.
    slot.fills = icon ? box.fills : [];
    slot.resize(box.width, box.height);
    if (!icon) {
      slot.layoutMode = 'VERTICAL';
      slot.itemSpacing = 8;
    }
    for (const child of [...(box.children ?? [])]) slot.appendChild(child);
    parent.insertChild((parent.children ?? []).indexOf(box), slot);
    [slot.x, slot.y] = [box.x, box.y];
    if (icon) slot.constraints = box.constraints;
    box.remove();
    if (icon) continue;
    if (parent.layoutMode !== 'NONE') slot.layoutSizingHorizontal = 'FILL';
    slot.primaryAxisSizingMode = 'AUTO';
    const chain: CanvasNode[] = [slot];
    while (chain[0] !== component) chain.unshift(chain[0].parent as unknown as CanvasNode);
    if (!grow(chain, true, run)) grown = false;
  }
  return grown;
}

// One slot property for the whole set, the first it was given, so that a redraw keeps what instances put in the slot.
function slotProperty(set: Frame): void {
  const [kept, ...others] = Object.entries(set.componentPropertyDefinitions).filter(([, property]) => property.type === 'SLOT').map(([id]) => id);
  if (!kept) return;
  for (const slot of set.findAll((node) => node.type === 'SLOT') as Frame[]) slot.componentPropertyReferences = { slotContentId: kept };
  for (const id of others) set.deleteComponentProperty(id);
}

// A text property for each text the showcase set, shared by every variant that shows it, in capitals or not: an instance
// keeps what was typed into it when it is swapped to another skin or state.
function textProperties(set: Frame): void {
  const held = Object.entries(set.componentPropertyDefinitions).filter(([, property]) => property.type === 'TEXT');
  const ids = new Map<string, { id: string; shows: string }>();
  const capitals = (words: string) => words === words.toUpperCase();
  for (const [id, property] of [...held].sort(([, a], [, b]) => Number(capitals(String(a.defaultValue))) - Number(capitals(String(b.defaultValue))))) {
    const shows = String(property.defaultValue);
    if (!ids.has(shows.toLowerCase())) ids.set(shows.toLowerCase(), { id, shows });
  }
  const used = new Set<string>();
  // What a slot holds is an instance's to replace, not to retype.
  const slotted = new Set((set.findAll((node) => node.type === 'SLOT') as Frame[]).flatMap((slot) => slot.findAll((node) => node.type === 'TEXT')));
  for (const text of set.findAll((node) => node.type === 'TEXT' && !slotted.has(node)) as Text[]) {
    const words = text.characters;
    if (!words) continue;
    let own = ids.get(words.toLowerCase());
    if (!own) {
      own = { id: set.addComponentProperty(words.replace(/[#\s]+/g, ' ').trim().slice(0, 40) || 'text', 'TEXT', words), shows: words };
      ids.set(words.toLowerCase(), own);
    }
    // The property holds one spelling: a skin that sets its words in capitals keeps doing so as a text case.
    if (own.shows !== words && capitals(words)) text.textCase = 'UPPER';
    text.componentPropertyReferences = { characters: own.id };
    used.add(own.id);
  }
  for (const [id] of held) if (!used.has(id)) set.deleteComponentProperty(id);
}

export async function buildLibrary(data: LibraryData): Promise<Built> {
  const fonts = await loadFonts(data.sets.flatMap((set) => set.variants.map((variant) => variant.tree)), data.font);
  let page = figma.root.children.find((candidate) => candidate.name === data.page);
  if (!page) {
    page = figma.createPage();
    page.name = data.page;
  }
  await figma.setCurrentPageAsync(page);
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

  const { draw, drawn } = artist({ icons: data.icons, font: data.font, fonts, pens, bindIcon });
  const backdrop = data.sets.find((set) => set.backdrop !== null)?.backdrop ?? null;
  const onSkin = backdrop !== null ? await skinBackdrop(data.skin, dark(backdrop), typeof backdrop === 'number' ? scheme[backdrop] : undefined) : null;
  const built: Built = { page: page.id, sets: [], texts: drawn.texts, standIns: fonts.standIns, unbound: [], uneven: drawn.uneven, stiff: [], arranged: { frames: 0, placed: [], unlike: [], off: 0 } };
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
    const opened = openSlots(component, run(component));
    if (!flow(component, run(component)) || !opened) built.stiff.push(path);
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
    if (spec.variants.every((variant) => variant.arrange)) continue;
    if (spec.variants.some((variant) => !variant.bind && !variant.arrange)) {
      textProperties(set);
      slotProperty(set);
    }
    layOut(set, spec.backdrop);
  }
  let top = 0;
  for (const set of stack) {
    set.x = 0;
    set.y = top;
    top += set.height + SET_GAP;
  }
  return built;
}
