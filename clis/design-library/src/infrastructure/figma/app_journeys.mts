// The script that draws one page of the ways through an area of the app, as `wf design app` planned it: copies of the
// area's drawn cells in the order one is reached from another, an arrow for each action that leads on, and the same ways
// as links of the prototype. Drawn anew each time, so it shows what the cells hold now.

import { held, REGULAR, STRONG, write } from './app_pages.mts';
import type { AppNode } from './app_pages.mts';

interface JourneyFrame {
  name: string;
  // The section of the area's page that holds the cell.
  section: string;
  x: number;
  y: number;
  // What stands over a frame no arrow leads to.
  start: string | null;
  notes: string;
  notesAt: number;
}

interface Arrow {
  label: string;
  points: [number, number][];
  // Brought up by a scenario or an address, not by a control.
  given: boolean;
  words: { x: number; y: number; width: number };
}

interface JourneyData {
  name: string;
  grid: string;
  cell: { width: number; height: number };
  frames: JourneyFrame[];
  arrows: Arrow[];
  links: { from: string; to: string; label: string; element: string | null; arrow: boolean }[];
}

interface Linked extends AppNode {
  clone(): Linked;
  findAll(wanted: (node: Linked) => boolean): Linked[];
  setReactionsAsync(reactions: unknown[]): Promise<void>;
  loadAsync(): Promise<void>;
  flowStartingPoints: { nodeId: string; name: string }[];
}

declare const figma: {
  root: { children: Linked[] };
  createPage(): Linked;
  createNodeFromSvg(svg: string): AppNode;
  setCurrentPageAsync(page: AppNode): Promise<void>;
  loadFontAsync(font: { family: string; style: string }): Promise<void>;
};

const INK = 'rgb(37, 99, 235)';
// Room around a line for its weight and its head.
const ROOM = 12;
const HEAD = 16;

function drawArrow(page: AppNode, { label, points, given, words }: Arrow): void {
  const [xs, ys] = [0, 1].map((axis) => points.map((point) => point[axis]));
  const [left, top] = [Math.min(...xs) - ROOM, Math.min(...ys) - ROOM];
  const [width, height] = [Math.ceil(Math.max(...xs) - left + ROOM), Math.ceil(Math.max(...ys) - top + ROOM)];
  const at = points.map(([x, y]) => [x - left, y - top]);
  const [endX, endY] = at[at.length - 1];
  const line = [...at.slice(0, -1), [endX - HEAD, endY]].map((point) => point.join(' ')).join(' L ');
  const dashes = given ? ' stroke-dasharray="10 8"' : '';
  const arrow = figma.createNodeFromSvg(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" fill="none">` +
      `<path d="M ${line}" stroke="${INK}" stroke-width="4" stroke-linejoin="round"${dashes}/>` +
      `<path d="M ${endX} ${endY} L ${endX - HEAD} ${endY - 10} L ${endX - HEAD} ${endY + 10} Z" fill="${INK}"/></svg>`,
  );
  page.appendChild(arrow);
  arrow.name = `arrow · ${label}`;
  [arrow.x, arrow.y] = [left, top];
  write(page, { name: `action · ${label}`, text: label, size: 20, strong: true, ...words });
}

// The layer an element became: named by its test id, by its words, or by both.
function layerOf(frame: Linked, element: string): Linked | undefined {
  const names = (node: Linked) => node.name === element || node.name.startsWith(`${element} · `) || node.name.endsWith(` · ${element}`);
  return frame.findAll(names)[0];
}

interface JourneyAnswer {
  page: string;
  id: string;
  frames: number;
  arrows: number;
  links: number;
  // Ways on that no layer could carry, as the control is not on the picture or its frame already leads on.
  unlinked: string[];
}

export async function drawJourneys(data: JourneyData): Promise<JourneyAnswer> {
  await figma.loadFontAsync(REGULAR);
  await figma.loadFontAsync(STRONG);
  const grid = figma.root.children.find((one) => one.name === data.grid);
  if (!grid) throw new Error(`no page ${data.grid}: run the pages package first`);
  await grid.loadAsync();
  const page = figma.root.children.find((one) => one.name === data.name) ?? figma.createPage();
  page.name = data.name;
  await figma.setCurrentPageAsync(page);
  for (const old of [...page.children]) old.remove();

  for (const arrow of data.arrows) drawArrow(page, arrow);
  const frames = new Map<string, Linked>();
  for (const plan of data.frames) {
    const cell = held(held(grid.children, 'SECTION', plan.section)?.children ?? [], 'FRAME', plan.name) as Linked | undefined;
    if (!cell) throw new Error(`the page ${data.grid} has no cell ${plan.name}: run the pages package first`);
    const frame = cell.clone();
    page.appendChild(frame);
    [frame.x, frame.y] = [plan.x, plan.y];
    frames.set(plan.name, frame);
    const under = { strong: false, x: plan.x, width: data.cell.width };
    if (plan.start) write(page, { ...under, name: 'start', text: plan.start, size: 24, strong: true, y: plan.y - 48 });
    if (plan.notes) write(page, { ...under, name: 'notes', text: plan.notes, size: 18, y: plan.y + plan.notesAt });
  }

  const led = new Set<string>();
  const unlinked: string[] = [];
  for (const link of data.links) {
    const [from, to] = [frames.get(link.from), frames.get(link.to)];
    if (!from || !to) continue;
    const layer = (link.element === null ? undefined : layerOf(from, link.element)) ?? (link.arrow ? from : undefined);
    if (!layer || led.has(layer.id)) {
      unlinked.push(`${link.from} → ${link.to} · ${link.label}`);
      continue;
    }
    led.add(layer.id);
    await layer.setReactionsAsync([{ trigger: { type: 'ON_CLICK' }, actions: [{ type: 'NODE', destinationId: to.id, navigation: 'NAVIGATE', transition: null, resetVideoPosition: false }] }]);
  }
  page.flowStartingPoints = data.frames.filter((plan) => plan.start).map((plan) => ({ nodeId: (frames.get(plan.name) as Linked).id, name: plan.section }));
  return { page: data.name, id: page.id, frames: frames.size, arrows: data.arrows.length, links: led.size, unlinked };
}
