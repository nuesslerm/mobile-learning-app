// The script that fills cells of the app's pages (`app_pages.mts`) from what a visit captured. An iPhone's cell shows the
// screenshot, with a layer without ink for each element the phone listed; a browser's is rebuilt from the layers the
// page was drawn from, as the library's components are. Pictures come with the upload this program does.

import { artist, loadFonts, paint } from './layers.mts';
import type { CanvasNode, Effect, Frame, Icon, Inks, Paint, Parent, TextFit, Tree } from './layers.mts';

interface FramePlan {
  section: string;
  cell: string;
  // Where its icons start among the program's.
  icons: number;
  shot?: string;
  boxes?: [number, number, number, number, string][];
  tree?: Tree;
}

interface FramesData {
  page: string;
  font: string;
  icons: Icon[];
  frames: FramePlan[];
}

interface FramesPage extends Parent {
  name: string;
  loadAsync(): Promise<void>;
  findAll(wanted: (node: CanvasNode) => boolean): CanvasNode[];
}

declare const figma: {
  root: { children: FramesPage[] };
  setCurrentPageAsync(page: FramesPage): Promise<void>;
  createRectangle(): CanvasNode & { resize(width: number, height: number): void };
};

// The page a package lands on.
const UPLOADED = '.transport';

const INKS: Inks = {
  ink: (colour) => paint(colour as Parameters<typeof paint>[0]),
  shade: (colour, [x, y, blur, spread], inside): Effect => {
    const { color, opacity } = paint(colour as Parameters<typeof paint>[0]);
    return { type: inside ? 'INNER_SHADOW' : 'DROP_SHADOW', color: { ...color, a: opacity }, offset: { x, y }, radius: blur, spread, visible: true, blendMode: 'NORMAL' };
  },
};

const within = (parent: Parent | undefined, name: string) => parent?.children.find((node) => node.name === name) as Frame | undefined;

// Each picture of the upload by its name, as the fill that shows it.
async function pictures(): Promise<(name: string) => Paint> {
  const page = figma.root.children.find((one) => one.name === UPLOADED);
  await page?.loadAsync();
  const fills = new Map((page?.findAll((node) => node.type === 'RECTANGLE') ?? []).map((node) => [node.name, (node.fills as { type: string; imageHash?: string }[])[0]?.imageHash]));
  return (name) => {
    const imageHash = fills.get(name);
    if (!imageHash) throw new Error(`the page ${UPLOADED} holds no picture ${name}: upload the package this program came with`);
    return { type: 'IMAGE', scaleMode: 'FILL', imageHash } as unknown as Paint;
  };
}

function nameElements(cell: Frame, boxes: NonNullable<FramePlan['boxes']>): void {
  for (const [x, y, width, height, name] of boxes) {
    const box = figma.createRectangle();
    cell.appendChild(box);
    box.name = name;
    box.fills = [];
    box.resize(Math.max(width, 0.01), Math.max(height, 0.01));
    [box.x, box.y] = [x, y];
  }
}

export async function drawFrames(data: FramesData): Promise<{ page: string; drawn: number; texts: TextFit[] }> {
  const page = figma.root.children.find((one) => one.name === data.page);
  if (!page) throw new Error(`no page ${data.page}: run the pages package first`);
  const picture = await pictures();
  const fonts = await loadFonts(data.frames.flatMap((frame) => (frame.tree ? [frame.tree] : [])), data.font);
  await figma.setCurrentPageAsync(page);
  const texts: TextFit[] = [];
  for (const frame of data.frames) {
    const cell = within(within(page, frame.section), frame.cell);
    if (!cell) throw new Error(`the page ${data.page} has no cell ${frame.cell}: run the pages package first`);
    for (const child of [...cell.children]) child.remove();
    cell.strokes = [];
    cell.fills = frame.shot === undefined ? [] : [picture(frame.shot)];
    nameElements(cell, frame.boxes ?? []);
    if (!frame.tree) continue;
    const { draw, drawn } = artist({ icons: data.icons.slice(frame.icons), font: data.font, fonts, pens: INKS, picture });
    draw(frame.tree, cell, 0, 0, frame.cell);
    // A text in the canvas's own font is as wide as on the page, or it is named here.
    texts.push(...drawn.texts.filter((text) => Math.abs(text.web - text.figma) > 2));
  }
  return { page: data.page, drawn: data.frames.length, texts };
}
