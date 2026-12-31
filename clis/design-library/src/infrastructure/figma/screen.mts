// The script `wf figma screen` writes: it reads, and changes nothing. Each frame of a page whose name starts with the
// asked one comes back as its drawn layers in reading order, boxes from the frame's corner, so `wf figma layout` can
// judge the screen from its geometry alone. A frame the author placed also says what it is set to and which variable
// each of those follows, and a placed layer that is neither frame nor instance is listed as foreign.

interface ScreenData {
  page: string;
  name: string;
}

interface ReadNode {
  id: string;
  type: string;
  name: string;
  visible: boolean;
  children?: ReadNode[];
  absoluteBoundingBox: { x: number; y: number; width: number; height: number } | null;
  clipsContent?: boolean;
  overflowDirection?: string;
  layoutPositioning?: string;
  characters?: string;
  componentProperties?: Record<string, { value: unknown }>;
  boundVariables?: Record<string, Alias | undefined>;
  [field: string]: unknown;
  getMainComponentAsync?(): Promise<{ name: string; parent: { name: string } | null } | null>;
}

interface Alias {
  id: string;
}

interface ReadPaint {
  type: string;
  visible?: boolean;
  color?: { r: number; g: number; b: number };
  boundVariables?: { color?: Alias };
}

// [fill | stroke | gap | padding | radius | layout, its value, the variable it follows as <collection>/<name> or '']
type Use = [string, string | number, string];
// [parent's place in the list or -1, i | f | t, name, x, y, width, height, what the kind adds, a placed frame's uses]
type Row = [number, string, string, number, number, number, number, (string | string[])?, Use[]?];

declare const figma: {
  root: { children: ReadNode[] };
  setCurrentPageAsync(page: ReadNode): Promise<void>;
  variables: {
    getVariableByIdAsync(id: string): Promise<{ name: string; variableCollectionId: string } | null>;
    getVariableCollectionByIdAsync(id: string): Promise<{ name: string } | null>;
  };
};

const SCROLLS: Record<string, string> = { VERTICAL: 'v', HORIZONTAL: 'h', BOTH: 'vh' };
const DRAWN = ['FRAME', 'INSTANCE', 'TEXT'];
const PADDING = ['paddingLeft', 'paddingRight', 'paddingTop', 'paddingBottom'];
const CORNERS = ['topLeftRadius', 'topRightRadius', 'bottomRightRadius', 'bottomLeftRadius'];

const followedNames = new Map<string, string>();

async function followed(alias: Alias | undefined): Promise<string> {
  if (!alias) return '';
  if (!followedNames.has(alias.id)) {
    const variable = await figma.variables.getVariableByIdAsync(alias.id);
    const collection = variable ? await figma.variables.getVariableCollectionByIdAsync(variable.variableCollectionId) : null;
    followedNames.set(alias.id, variable ? `${collection?.name ?? ''}/${variable.name}` : '');
  }
  return followedNames.get(alias.id) ?? '';
}

function hex(color: { r: number; g: number; b: number }): string {
  return `#${[color.r, color.g, color.b].map((part) => Math.round(part * 255).toString(16).padStart(2, '0')).join('')}`;
}

// What a frame is set to that a token or a colour of the library could hold, each once.
async function uses(node: ReadNode): Promise<Use[]> {
  const found: Use[] = [];
  const paints = async (what: string, all: unknown) => {
    for (const paint of (Array.isArray(all) ? all : []) as ReadPaint[]) {
      if (paint.visible === false) continue;
      found.push(paint.type === 'SOLID' && paint.color ? [what, hex(paint.color), await followed(paint.boundVariables?.color)] : [what, paint.type.toLowerCase(), '']);
    }
  };
  const sized = async (what: string, fields: string[]) => {
    for (const field of fields) {
      const value = node[field];
      if (typeof value === 'number' && value !== 0) found.push([what, value, await followed(node.boundVariables?.[field])]);
    }
  };
  await paints('fill', node.fills);
  await paints('stroke', node.strokes);
  if (node.layoutMode === 'HORIZONTAL' || node.layoutMode === 'VERTICAL') {
    if (node.primaryAxisAlignItems !== 'SPACE_BETWEEN') await sized('gap', ['itemSpacing']);
    await sized('padding', PADDING);
  } else if ((node.children ?? []).length > 0) {
    found.push(['layout', 'none', '']);
  }
  await sized('radius', CORNERS);
  const seen = new Set<string>();
  return found.filter((one) => !seen.has(JSON.stringify(one)) && Boolean(seen.add(JSON.stringify(one))));
}

// c: it hides what overflows, v and h: it scrolls that way, a: it is placed out of its parent's flow.
function flags(node: ReadNode): string {
  return `${node.clipsContent ? 'c' : ''}${SCROLLS[node.overflowDirection ?? ''] ?? ''}${node.layoutPositioning === 'ABSOLUTE' ? 'a' : ''}`;
}

// What a plain frame's row ends with: its flags and what it uses, each left out when nothing follows it.
async function frameCells(node: ReadNode, inside: boolean): Promise<[] | [string] | [string, Use[]]> {
  const own = flags(node);
  const used = !inside && node.type === 'FRAME' ? await uses(node) : [];
  if (used.length > 0) return [own, used];
  return own ? [own] : [];
}

export async function readScreens(data: ScreenData) {
  const page = figma.root.children.find((candidate) => candidate.name === data.page);
  if (!page) throw new Error(`no page named ${data.page}`);
  await figma.setCurrentPageAsync(page);
  const screens = [];
  const bare = (type: string) => type !== 'FRAME' && type !== 'INSTANCE';
  for (const frame of (page.children ?? []).filter((node) => node.type === 'FRAME' && node.name.startsWith(data.name))) {
    const origin = frame.absoluteBoundingBox ?? { x: 0, y: 0, width: 0, height: 0 };
    const layers: Row[] = [];
    const skins = new Set<string>();
    const foreign: [string, string][] = [];
    const read = async (node: ReadNode, parent: number, inside: boolean): Promise<void> => {
      const at = node.absoluteBoundingBox;
      if (!node.visible || !at) return;
      if (!inside && bare(node.type)) foreign.push([node.name, node.type]);
      if (!DRAWN.includes(node.type)) return;
      const box = [at.x - origin.x, at.y - origin.y, at.width, at.height].map((value) => Math.round(value * 100) / 100) as [number, number, number, number];
      const place = layers.length;
      if (node.type === 'TEXT') {
        layers.push([parent, 't', node.name, ...box, (node.characters ?? '').slice(0, 24)]);
        return;
      }
      const main = node.type === 'INSTANCE' && !inside ? await node.getMainComponentAsync?.() : null;
      if (main) {
        const picked = (property: string) => String(node.componentProperties?.[property]?.value ?? '');
        skins.add(picked('Skin'));
        layers.push([parent, 'i', node.name, ...box, [main.parent?.name ?? main.name, picked('State'), picked('Skin'), flags(node)]]);
      } else {
        layers.push([parent, 'f', node.name, ...box, ...(await frameCells(node, inside))]);
      }
      for (const child of node.children ?? []) await read(child, place, inside || Boolean(main));
    };
    for (const child of frame.children ?? []) await read(child, -1, false);
    screens.push({ name: frame.name, id: frame.id, skins: [...skins], size: [origin.width, origin.height], layers, uses: await uses(frame), foreign });
  }
  return { page: data.page, screens };
}
