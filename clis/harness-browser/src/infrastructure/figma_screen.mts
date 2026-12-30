// The script `wf figma screen` writes: it reads, and changes nothing. Each frame of a page whose name starts with the
// asked one comes back as its drawn layers in reading order, boxes from the frame's corner, so `wf figma layout` can
// judge the screen from its geometry alone.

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
  getMainComponentAsync?(): Promise<{ name: string; parent: { name: string } | null } | null>;
}

// [parent's place in the list or -1, i | f | t, name, x, y, width, height, what the kind adds]
type Row = [number, string, string, number, number, number, number, (string | string[])?];

declare const figma: { root: { children: ReadNode[] }; setCurrentPageAsync(page: ReadNode): Promise<void> };

const SCROLLS: Record<string, string> = { VERTICAL: 'v', HORIZONTAL: 'h', BOTH: 'vh' };
const DRAWN = ['FRAME', 'INSTANCE', 'TEXT'];

// c: it hides what overflows, v and h: it scrolls that way, a: it is placed out of its parent's flow.
function flags(node: ReadNode): string {
  return `${node.clipsContent ? 'c' : ''}${SCROLLS[node.overflowDirection ?? ''] ?? ''}${node.layoutPositioning === 'ABSOLUTE' ? 'a' : ''}`;
}

export async function readScreens(data: ScreenData) {
  const page = figma.root.children.find((candidate) => candidate.name === data.page);
  if (!page) throw new Error(`no page named ${data.page}`);
  await figma.setCurrentPageAsync(page);
  const screens = [];
  for (const frame of (page.children ?? []).filter((node) => node.type === 'FRAME' && node.name.startsWith(data.name))) {
    const origin = frame.absoluteBoundingBox ?? { x: 0, y: 0, width: 0, height: 0 };
    const layers: Row[] = [];
    const skins = new Set<string>();
    const read = async (node: ReadNode, parent: number, inside: boolean): Promise<void> => {
      const at = node.absoluteBoundingBox;
      if (!node.visible || !at || !DRAWN.includes(node.type)) return;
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
        const own = flags(node);
        layers.push(own ? [parent, 'f', node.name, ...box, own] : [parent, 'f', node.name, ...box]);
      }
      for (const child of node.children ?? []) await read(child, place, inside || Boolean(main));
    };
    for (const child of frame.children ?? []) await read(child, -1, false);
    screens.push({ name: frame.name, id: frame.id, skins: [...skins], size: [origin.width, origin.height], layers });
  }
  return { page: data.page, screens };
}
