// The script `wf figma sheet` writes: every drawn state of one skin as a detached copy at the web render's scale, each on
// its backdrop at a whole pixel, on a page of its own. One screenshot of the sheet then holds them all, and the answer
// says where each text sits in its tile, so the comparison can judge text by its box instead of its glyphs.

type Colour = string | [string, number];

interface Tile {
  key: string;
  set: string;
  variant: string;
  backdrop: Colour | null;
}

interface SheetData {
  page: string;
  sheet: string;
  scale: number;
  // `Light` or `Dark`: the mode of the Scheme collection the sheet stands in; without it the file's default.
  scheme?: string | null;
  tiles: Tile[];
}

interface Paint {
  type: 'SOLID';
  color: { r: number; g: number; b: number };
  opacity: number;
}

interface SheetNode {
  id: string;
  type: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  children: SheetNode[];
  fills: Paint[] | symbol;
  visible: boolean;
  absoluteBoundingBox: { x: number; y: number; width: number; height: number };
  clipsContent: boolean;
  appendChild(child: SheetNode): void;
  remove(): void;
  resize(width: number, height: number): void;
  rescale(scale: number): void;
  createInstance(): SheetNode;
  detachInstance(): SheetNode;
  findAll(wanted: (node: SheetNode) => boolean): SheetNode[];
  setExplicitVariableModeForCollection(collection: SheetCollection, mode: string): void;
}

interface SheetCollection {
  name: string;
  modes: { modeId: string; name: string }[];
}

interface SheetFigma {
  root: { children: SheetNode[] };
  variables: { getLocalVariableCollectionsAsync(): Promise<SheetCollection[]> };
  createPage(): SheetNode;
  createFrame(): SheetNode;
  setCurrentPageAsync(page: SheetNode): Promise<void>;
}

interface Sheet {
  page: string;
  sheet: string;
  scale: number;
  width: number;
  height: number;
  boxes: Record<string, [number, number, number, number]>;
  texts: Record<string, [number, number, number, number, string][]>;
  missing: string[];
}

declare const figma: SheetFigma;

const TILE_GAP = 16;
// Figma renders no picture wider or taller than this many pixels: a larger sheet comes back scaled down.
const SHEET_LIMIT = 32768;
const SHEET_WIDTHS = [4096, 8192, 16384, SHEET_LIMIT];

interface Laid {
  at: [number, number][];
  width: number;
  height: number;
}

/** The tiles in rows no wider than `within`, in their order: where each stands, and the size of them all. */
function laid(sizes: [number, number][], within: number): Laid {
  const all: Laid = { at: [], width: 1, height: 1 };
  let [x, y, row] = [0, 0, 0];
  for (const [width, height] of sizes) {
    if (x > 0 && x + width > within) {
      x = 0;
      y += row + TILE_GAP;
      row = 0;
    }
    all.at.push([x, y]);
    all.width = Math.max(all.width, x + width);
    all.height = Math.max(all.height, y + height);
    x += width + TILE_GAP;
    row = Math.max(row, height);
  }
  return all;
}

function solid(colour: Colour): Paint {
  const [hex, alpha] = typeof colour === 'string' ? [colour, 1] : colour;
  const n = Number.parseInt(hex.slice(1), 16);
  return { type: 'SOLID', color: { r: ((n >> 16) & 255) / 255, g: ((n >> 8) & 255) / 255, b: (n & 255) / 255 }, opacity: alpha };
}

function hex(text: SheetNode): string {
  const paint = Array.isArray(text.fills) ? text.fills.find((fill) => fill.type === 'SOLID') : undefined;
  const parts = paint ? [paint.color.r, paint.color.g, paint.color.b] : [0, 0, 0];
  return `#${parts.map((part) => Math.round(part * 255).toString(16).padStart(2, '0')).join('')}`;
}

export async function buildSheet(data: SheetData): Promise<Sheet> {
  const library = figma.root.children.find((page) => page.name === data.page);
  if (!library) throw new Error(`no page named ${data.page}: draw the library first`);
  await figma.setCurrentPageAsync(library);
  figma.root.children.find((page) => page.name === data.sheet)?.remove();
  const page = figma.createPage();
  page.name = data.sheet;
  const sheet = figma.createFrame();
  sheet.name = data.sheet;
  sheet.fills = [];
  page.appendChild(sheet);
  if (data.scheme) {
    const collection = (await figma.variables.getLocalVariableCollectionsAsync()).find((one) => one.name === 'Scheme');
    const mode = collection?.modes.find((one) => one.name === data.scheme);
    if (!collection || !mode) throw new Error(`the file has no ${data.scheme} mode in a Scheme collection: draw the library from both appearances first (wf figma script --light)`);
    sheet.setExplicitVariableModeForCollection(collection, mode.modeId);
  }
  const built: Sheet = { page: page.id, sheet: sheet.id, scale: data.scale, width: 1, height: 1, boxes: {}, texts: {}, missing: [] };
  const sets = new Map<string, SheetNode>();
  for (const set of library.findAll((node) => node.type === 'COMPONENT_SET')) if (!sets.has(set.name)) sets.set(set.name, set);
  const drawn: { tile: Tile; variant: SheetNode }[] = [];
  for (const tile of data.tiles) {
    const variant = sets.get(tile.set)?.children.find((node) => node.name === tile.variant);
    if (variant) drawn.push({ tile, variant });
    else built.missing.push(tile.key);
  }
  const sizes = drawn.map(({ variant }): [number, number] => [Math.round(variant.width * data.scale), Math.round(variant.height * data.scale)]);
  const fit = SHEET_WIDTHS.map((within) => laid(sizes, within)).find((one) => one.width <= SHEET_LIMIT && one.height <= SHEET_LIMIT);
  if (!fit) throw new Error(`the ${sizes.length} states fit no sheet of ${SHEET_LIMIT} pixels a side, the most Figma renders in one picture: judge fewer states in one sheet`);
  for (const [nth, { tile, variant }] of drawn.entries()) {
    const [[x, y], [width, height]] = [fit.at[nth], sizes[nth]];
    const backdrop = figma.createFrame();
    backdrop.name = tile.key;
    backdrop.resize(width, height);
    backdrop.fills = tile.backdrop ? [solid(tile.backdrop)] : [];
    backdrop.clipsContent = true;
    sheet.appendChild(backdrop);
    backdrop.x = x;
    backdrop.y = y;
    const instance = variant.createInstance();
    backdrop.appendChild(instance);
    // Figma moves the layers of a rescaled instance by up to a pixel; a detached copy scales as drawn.
    const copy = instance.detachInstance();
    // Read before scaling: Figma lays a scaled text out again, narrower, and its box in the library is the one to judge.
    const corner = copy.absoluteBoundingBox;
    built.texts[tile.key] = copy.findAll((node) => node.type === 'TEXT' && node.visible).map((text) => {
      const at = text.absoluteBoundingBox;
      return [(at.x - corner.x) * data.scale, (at.y - corner.y) * data.scale, at.width * data.scale, at.height * data.scale, hex(text)];
    });
    copy.rescale(data.scale);
    copy.x = 0;
    copy.y = 0;
    built.boxes[tile.key] = [x, y, width, height];
  }
  [built.width, built.height] = [fit.width, fit.height];
  sheet.resize(built.width, built.height);
  return built;
}
