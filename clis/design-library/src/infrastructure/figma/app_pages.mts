// The script that lays out two pages of the app's screens, one a platform, as `wf design app` planned them: a section
// a route, the route's states as columns, the skins as rows, and a link to the same section on the other platform. What
// a cell holds is drawn by `app_frames.mts` and stays when the pages are laid out again. Answers what is not as planned.

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface LabelPlan {
  name: string;
  text: string;
  size: number;
  strong: boolean;
  x: number;
  y: number;
  width: number;
}

interface CellPlan {
  name: string;
  x: number;
  y: number;
  // Why the visit has no picture of it.
  why?: string;
  // What vision models said of it beside its twin.
  verdict?: unknown;
}

interface SectionPlan extends Box {
  name: string;
  labels: LabelPlan[];
  cells: CellPlan[];
  twin: { page: string; text: string; x: number; y: number };
}

interface AppData {
  cell: { width: number; height: number };
  pages: { name: string; sections: SectionPlan[] }[];
}

export interface AppNode extends Box {
  id: string;
  type: string;
  name: string;
  children: AppNode[];
  characters: string;
  fontName: { family: string; style: string };
  fontSize: number;
  lineHeight: { unit: string; value: number };
  textAutoResize: string;
  textAlignHorizontal: string;
  hyperlink: { type: string; value: string } | null;
  fills: unknown;
  strokes: unknown;
  strokeWeight: number;
  dashPattern: number[];
  clipsContent: boolean;
  appendChild(child: AppNode): void;
  remove(): void;
  setSharedPluginData(namespace: string, key: string, value: string): void;
  resize(width: number, height: number): void;
  resizeWithoutConstraints(width: number, height: number): void;
}

declare const figma: {
  root: { children: AppNode[] };
  createPage(): AppNode;
  createSection(): AppNode;
  createFrame(): AppNode;
  createText(): AppNode;
  setCurrentPageAsync(page: AppNode): Promise<void>;
  loadFontAsync(font: { family: string; style: string }): Promise<void>;
};

export const REGULAR = { family: 'Inter', style: 'Regular' };
export const STRONG = { family: 'Inter', style: 'Semi Bold' };
const DASHES = { type: 'SOLID', color: { r: 0.6, g: 0.6, b: 0.6 }, opacity: 1 };
const INSET = 32;

export const held = (nodes: AppNode[], type: string, name: string) => nodes.find((node) => node.type === type && node.name === name);

export function write(section: AppNode, plan: LabelPlan): AppNode {
  const text = figma.createText();
  section.appendChild(text);
  text.name = plan.name;
  text.fontName = plan.strong ? STRONG : REGULAR;
  text.fontSize = plan.size;
  text.lineHeight = { unit: 'PIXELS', value: Math.round(plan.size * 1.3) };
  text.characters = plan.text;
  text.textAutoResize = 'HEIGHT';
  text.resize(plan.width, text.height);
  text.x = plan.x;
  text.y = plan.y;
  return text;
}

// A cell no visit filled says why, in a dashed outline: an empty one would look like a screen that is black.
function leaveEmpty(cell: AppNode, why: string, width: number): void {
  for (const child of [...cell.children]) child.remove();
  cell.fills = [];
  cell.strokes = [DASHES];
  cell.strokeWeight = 2;
  cell.dashPattern = [12, 12];
  write(cell, { name: 'why', text: `Not captured\n${why}`, size: 20, strong: false, x: INSET, y: INSET, width: width - 2 * INSET });
}

function layOut(section: AppNode, plan: SectionPlan, { width, height }: AppData['cell']): void {
  const wanted = new Set(plan.cells.map((cell) => cell.name));
  for (const child of [...section.children]) if (child.type !== 'FRAME' || !wanted.has(child.name)) child.remove();
  for (const label of plan.labels) write(section, label);
  for (const one of plan.cells) {
    const old = held(section.children, 'FRAME', one.name);
    const cell = old ?? figma.createFrame();
    cell.name = one.name;
    section.appendChild(cell);
    cell.resize(width, height);
    [cell.x, cell.y] = [one.x, one.y];
    cell.clipsContent = true;
    cell.setSharedPluginData('wf_design', 'verdict', one.verdict === undefined ? '' : JSON.stringify(one.verdict));
    if (one.why !== undefined) leaveEmpty(cell, one.why, width);
    else if (held(cell.children, 'TEXT', 'why')) {
      for (const child of [...cell.children]) child.remove();
      cell.strokes = [];
    }
  }
  section.resizeWithoutConstraints(plan.width, plan.height);
  [section.x, section.y] = [plan.x, plan.y];
}

interface LaidOut {
  name: string;
  id: string;
  sections: number;
  cells: number;
  // Cells a visit captured that hold nothing yet.
  undrawn: string[];
}

export async function layOutApp(data: AppData): Promise<{ pages: LaidOut[]; findings: string[] }> {
  await figma.loadFontAsync(REGULAR);
  await figma.loadFontAsync(STRONG);
  const sections = new Map<string, AppNode>();
  const pages = data.pages.map((plan) => {
    const page = figma.root.children.find((one) => one.name === plan.name) ?? figma.createPage();
    page.name = plan.name;
    return { plan, page };
  });
  for (const { plan, page } of pages) {
    await figma.setCurrentPageAsync(page);
    const routes = new Set(plan.sections.map((section) => section.name));
    for (const extra of [...page.children]) if (!routes.has(extra.name)) extra.remove();
    for (const one of plan.sections) {
      const section = held(page.children, 'SECTION', one.name) ?? figma.createSection();
      section.name = one.name;
      page.appendChild(section);
      layOut(section, one, data.cell);
      sections.set(`${plan.name}/${one.name}`, section);
    }
  }
  const findings: string[] = [];
  const laid: LaidOut[] = [];
  for (const { plan, page } of pages) {
    await figma.setCurrentPageAsync(page);
    const undrawn: string[] = [];
    for (const one of plan.sections) {
      const section = sections.get(`${plan.name}/${one.name}`) as AppNode;
      const twin = sections.get(`${one.twin.page}/${one.name}`);
      if (!twin) findings.push(`${one.name} has no section on ${one.twin.page}`);
      else {
        const link = write(section, { name: 'twin', text: one.twin.text, size: 28, strong: false, x: one.twin.x, y: one.twin.y, width: 400 });
        link.hyperlink = { type: 'NODE', value: twin.id };
      }
      for (const cell of one.cells) {
        const drawn = held(section.children, 'FRAME', cell.name);
        if (cell.why === undefined && !drawn?.children.length) undrawn.push(cell.name);
      }
    }
    laid.push({ name: plan.name, id: page.id, sections: plan.sections.length, cells: plan.sections.reduce((sum, section) => sum + section.cells.length, 0), undrawn });
  }
  return { pages: laid, findings };
}
