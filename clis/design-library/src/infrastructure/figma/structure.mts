// The script `wf design structure` writes: the library file's pages laid out as planned. Every component is a named
// section holding a strict grid, its showcase states the rows and the page's columns across: the component set itself
// on the sets page, instances standing in a skin's and an appearance's variable modes on the others. A heading links
// each section to the same component on the other pages. It then reads the file back and answers what is not as planned;
// with `check` it only reads, and with `on` it lays out and reads only the pages named there.

interface Column {
  label: string;
  skin: string;
  scheme: string | null;
}

interface PagePlan {
  name: string;
  sets?: boolean;
  columns: Column[];
}

interface StructureData {
  pages: PagePlan[];
  items: { set: string; states: string[] }[];
  check?: boolean;
  on?: string[];
}

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

interface StructureNode extends Box {
  id: string;
  type: string;
  name: string;
  children: StructureNode[];
  parent: StructureNode | null;
  characters: string;
  fontName: { family: string; style: string };
  fontSize: number;
  lineHeight: { unit: string; value: number };
  textAutoResize: string;
  hyperlink: { type: string; value: string } | null;
  fills: unknown;
  layoutMode: string;
  clipsContent: boolean;
  explicitVariableModes?: Record<string, string>;
  absoluteBoundingBox: Box;
  appendChild(child: StructureNode): void;
  remove(): void;
  resize(width: number, height: number): void;
  resizeWithoutConstraints(width: number, height: number): void;
  createInstance(): StructureNode;
  getMainComponentAsync(): Promise<StructureNode | null>;
  findAll(wanted: (node: StructureNode) => boolean): StructureNode[];
  setExplicitVariableModeForCollection(collection: Modes, mode: string): void;
}

interface Modes {
  id: string;
  name: string;
  modes: { modeId: string; name: string }[];
}

interface StructureFigma {
  root: { children: StructureNode[] };
  variables: {
    getLocalVariableCollectionsAsync(): Promise<Modes[]>;
    getLocalVariablesAsync(): Promise<{ id: string; name: string; variableCollectionId: string }[]>;
    setBoundVariableForPaint(paint: object, field: 'color', variable: object): object;
  };
  createPage(): StructureNode;
  createSection(): StructureNode;
  createFrame(): StructureNode;
  createText(): StructureNode;
  setCurrentPageAsync(page: StructureNode): Promise<void>;
  loadFontAsync(font: { family: string; style: string }): Promise<void>;
}

interface Finding {
  page: string;
  section?: string;
  what: string;
}

interface Structured {
  drawn: boolean;
  pages: { name: string; sections: number; cells: number }[];
  findings: Finding[];
}

declare const figma: StructureFigma;

const PAD = 48;
const GAP = 24;
const SET_PAD = 24;
const ROW_LABELS = 200;
const HEADING = 44;
const LINKS = 32;
const COLUMN_LABELS = 28;
const NARROWEST = 96;
const BETWEEN_SECTIONS = 96;
const REGULAR = { family: 'Inter', style: 'Regular' };
const STRONG = { family: 'Inter', style: 'Semi Bold' };

const variantName = (skin: string, state: string) => `Skin=${skin}, State=${state}`;
const cellName = (column: Column, state: string) => `${column.label}/${state}`;
const named = (nodes: StructureNode[], type: string, name: string) => nodes.find((node) => node.type === type && node.name === name);
const pageNamed = (name: string) => figma.root.children.find((page) => page.name === name);
const asked = (data: StructureData) => data.pages.filter((plan) => data.on?.includes(plan.name) ?? true);

// Where each column and row starts, the widest and tallest cell deciding, and the size of the whole grid.
function grid(sizes: (Box | undefined)[][], columns: number) {
  const wide = Array.from({ length: columns }, (_, c) => Math.max(NARROWEST, ...sizes.map((row) => row[c]?.width ?? 0)));
  const tall = sizes.map((row) => Math.max(1, ...row.map((cell) => cell?.height ?? 0)));
  const starts = (lengths: number[]) => lengths.map((_, at) => lengths.slice(0, at).reduce((sum, length) => sum + length + GAP, 0));
  const span = (lengths: number[]) => lengths.reduce((sum, length) => sum + length, 0) + GAP * Math.max(0, lengths.length - 1);
  return { xs: starts(wide), ys: starts(tall), wide, width: span(wide), height: span(tall) };
}

function label(section: StructureNode, name: string, characters: string, strong: boolean, size: number, x: number, y: number): StructureNode {
  const text = figma.createText();
  section.appendChild(text);
  text.name = name;
  text.fontName = strong ? STRONG : REGULAR;
  text.fontSize = size;
  text.lineHeight = { unit: 'PIXELS', value: Math.round(size * 1.4) };
  text.textAutoResize = 'WIDTH_AND_HEIGHT';
  text.characters = characters;
  text.x = x;
  text.y = y;
  return text;
}

// Every page's section of every component, a missing one made empty: a link needs the section it leads to, laid out yet or not.
async function everySection(data: StructureData): Promise<Map<string, StructureNode>> {
  const sections = new Map<string, StructureNode>();
  for (const plan of data.pages) {
    const page = pageNamed(plan.name) ?? figma.createPage();
    page.name = plan.name;
    await figma.setCurrentPageAsync(page);
    for (const item of data.items) {
      const section = named(page.children, 'SECTION', item.set) ?? figma.createSection();
      section.name = item.set;
      page.appendChild(section);
      sections.set(`${plan.name}/${item.set}`, section);
    }
  }
  return sections;
}

async function draw(data: StructureData): Promise<void> {
  await figma.loadFontAsync(REGULAR);
  await figma.loadFontAsync(STRONG);
  const holder = data.pages.find((page) => page.sets);
  const library = holder && pageNamed(holder.name);
  if (!library) throw new Error(`no page named ${holder?.name}: draw the library first (wf design script --page ${holder?.name})`);
  await figma.setCurrentPageAsync(library);
  const sets = library.findAll((node) => node.type === 'COMPONENT_SET');
  const collections = await figma.variables.getLocalVariableCollectionsAsync();
  const [skins, schemes] = ['Skin', 'Scheme'].map((name) => collections.find((one) => one.name === name));
  const backdrop = skins && (await figma.variables.getLocalVariablesAsync()).find((one) => one.variableCollectionId === skins.id && one.name === 'backdrop');
  const stand = (frame: StructureNode, collection: Modes | undefined, mode: string | null) => {
    const found = collection?.modes.find((one) => one.name === mode);
    if (collection && found) frame.setExplicitVariableModeForCollection(collection, found.modeId);
  };
  const onBackdrop = (frame: StructureNode, column: Column) => {
    frame.fills = backdrop ? [figma.variables.setBoundVariableForPaint({ type: 'SOLID', color: { r: 0, g: 0, b: 0 }, opacity: 1 }, 'color', backdrop)] : [];
    stand(frame, skins, column.skin);
    stand(frame, schemes, column.scheme);
  };
  const sections = await everySection(data);
  for (const plan of asked(data)) {
    await figma.setCurrentPageAsync(pageNamed(plan.name) as StructureNode);
    let top = 0;
    for (const item of data.items) {
      const set = named(sets, 'COMPONENT_SET', item.set);
      const section = sections.get(`${plan.name}/${item.set}`) as StructureNode;
      for (const child of [...section.children]) if (child !== set) child.remove();
      const variants = item.states.map((state) => plan.columns.map((column) => set?.children.find((node) => node.name === variantName(column.skin, state))));
      const { xs, ys, wide, width, height } = grid(variants, plan.columns.length);
      const [left, upper] = [PAD + ROW_LABELS + SET_PAD, PAD + HEADING + LINKS + COLUMN_LABELS + SET_PAD];
      if (plan.sets && set) {
        // A column's backdrop stands behind the set, in its skin's mode: one set shows every skin on its own ground.
        plan.columns.forEach((column, c) => {
          const ground = figma.createFrame();
          section.appendChild(ground);
          ground.name = `ground:${column.label}`;
          ground.x = left + xs[c] - GAP / 2;
          ground.y = upper - SET_PAD;
          ground.resize(wide[c] + GAP, height + 2 * SET_PAD);
          onBackdrop(ground, column);
        });
        section.appendChild(set);
        set.layoutMode = 'NONE';
        set.fills = [];
        set.x = left - SET_PAD;
        set.y = upper - SET_PAD;
        set.resize(width + 2 * SET_PAD, height + 2 * SET_PAD);
      }
      variants.forEach((row, r) =>
        row.forEach((variant, c) => {
          if (!variant) return;
          if (plan.sets) {
            variant.x = SET_PAD + xs[c];
            variant.y = SET_PAD + ys[r];
            return;
          }
          const cell = figma.createFrame();
          section.appendChild(cell);
          cell.name = cellName(plan.columns[c], item.states[r]);
          cell.x = left + xs[c];
          cell.y = upper + ys[r];
          cell.resize(variant.width, variant.height);
          cell.clipsContent = true;
          onBackdrop(cell, plan.columns[c]);
          cell.appendChild(variant.createInstance());
        }),
      );
      label(section, 'heading', item.set, true, 24, PAD, PAD);
      plan.columns.forEach((column, c) => label(section, `column:${column.label}`, column.label, true, 12, left + xs[c], PAD + HEADING + LINKS));
      item.states.forEach((state, r) => label(section, `row:${state}`, state, false, 12, PAD, upper + ys[r]));
      section.resizeWithoutConstraints(left + width + SET_PAD + PAD, upper + height + SET_PAD + PAD);
      section.x = 0;
      section.y = top;
      top += section.height + BETWEEN_SECTIONS;
    }
  }
  for (const plan of asked(data)) {
    await figma.setCurrentPageAsync(pageNamed(plan.name) as StructureNode);
    for (const item of data.items) {
      const section = sections.get(`${plan.name}/${item.set}`) as StructureNode;
      let x = PAD;
      for (const other of data.pages.filter((page) => page !== plan)) {
        const link = label(section, `link:${other.name}`, other.name, false, 12, x, PAD + HEADING);
        link.hyperlink = { type: 'NODE', value: (sections.get(`${other.name}/${item.set}`) as StructureNode).id };
        x += link.width + GAP;
      }
    }
  }
}

const same = (a: number, b: number) => Math.abs(a - b) < 0.01;

type Off = (what: string) => void;
type Standing = (collection: string, name: string | null) => readonly [string, string | undefined] | undefined;
type Cells = (StructureNode | undefined)[][];

function readLinks(data: StructureData, plan: PagePlan, set: string, section: StructureNode, off: Off): void {
  for (const other of data.pages.filter((one) => one !== plan)) {
    const target = named(pageNamed(other.name)?.children ?? [], 'SECTION', set);
    const link = named(section.children, 'TEXT', `link:${other.name}`)?.hyperlink;
    if (!target || link?.type !== 'NODE' || link.value !== target.id) off(`no link to ${other.name}`);
  }
}

// A cell shows the variant of its row and column, and stands in its column's skin and appearance.
async function readCell(cell: StructureNode, set: string, column: Column, state: string, mode: Standing, off: Off): Promise<void> {
  const shown = await cell.children.find((node) => node.type === 'INSTANCE')?.getMainComponentAsync();
  if (shown?.name !== variantName(column.skin, state) || shown.parent?.name !== set) off(`the cell ${cell.name} shows ${shown ? `${shown.parent?.name}/${shown.name}` : 'no instance'}`);
  for (const [collection, wanted] of [['Skin', column.skin], ['Scheme', column.scheme]] as const) {
    const stands = mode(collection, wanted);
    if (stands && cell.explicitVariableModes?.[stands[0]] !== stands[1]) off(`the cell ${cell.name} does not stand in ${collection} ${wanted}`);
  }
}

// The cells the plan says, row by row; a missing one and one that shows another variant are findings.
async function readCells(plan: PagePlan, item: StructureData['items'][number], section: StructureNode, mode: Standing, off: Off): Promise<Cells> {
  const set = plan.sets ? named(section.children, 'COMPONENT_SET', item.set) : undefined;
  if (plan.sets && !set) off('the set is not in its section');
  const cells: Cells = [];
  for (const state of item.states) {
    const row: (StructureNode | undefined)[] = [];
    for (const column of plan.columns) {
      const cell = plan.sets ? set?.children.find((node) => node.name === variantName(column.skin, state)) : named(section.children, 'FRAME', cellName(column, state));
      row.push(cell);
      if (!cell && (!plan.sets || set)) off(`no cell ${cellName(column, state)}`);
      if (cell && !plan.sets) await readCell(cell, item.set, column, state, mode, off);
    }
    cells.push(row);
  }
  return cells;
}

// Strict: a column is one line of left edges, a row one line of top edges, and neither runs into the next.
function readLines(plan: PagePlan, states: string[], section: StructureNode, cells: Cells, off: Off): void {
  const at = (cell: StructureNode | undefined) => cell?.absoluteBoundingBox;
  const lines = { column: plan.columns.map((_, c) => cells.map((row) => at(row[c]))), row: cells.map((row) => row.map(at)) };
  for (const [kind, side, length, names] of [['column', 'x', 'width', plan.columns.map((column) => column.label)], ['row', 'y', 'height', states]] as const) {
    lines[kind].forEach((along, i) => {
      const first = along.find(Boolean);
      if (!first) return;
      if (!along.every((box) => !box || same(box[side], first[side]))) off(`the ${kind} ${names[i]} is not one line`);
      const next = lines[kind][i + 1]?.find(Boolean);
      const reach = Math.max(...along.map((box) => (box ? box[side] + box[length] : 0)));
      if (next && next[side] < reach) off(`the ${kind} ${names[i]} runs into ${names[i + 1]}`);
      const text = named(section.children, 'TEXT', `${kind}:${names[i]}`);
      if (!text || !same(text.absoluteBoundingBox[side], first[side])) off(`the ${kind} ${names[i]} has no label on its line`);
    });
  }
}

// What the file holds that the plan does not say, and what the plan says that the file does not hold.
async function read(data: StructureData): Promise<Pick<Structured, 'pages' | 'findings'>> {
  const findings: Finding[] = [];
  const pages: Structured['pages'] = [];
  const collections = await figma.variables.getLocalVariableCollectionsAsync();
  const mode: Standing = (collection, name) => {
    const found = collections.find((one) => one.name === collection);
    return found ? ([found.id, found.modes.find((one) => one.name === name)?.modeId] as const) : undefined;
  };
  // Figma loads a page's nodes only once it was shown, and a link is checked against the page it leads to.
  for (const plan of data.pages) {
    const page = pageNamed(plan.name);
    if (page) await figma.setCurrentPageAsync(page);
  }
  const order = data.pages.map((plan) => figma.root.children.findIndex((page) => page.name === plan.name));
  if (order.some((at, i) => at >= 0 && order.slice(0, i).some((before) => before > at))) findings.push({ page: '', what: `the pages are not in the order ${data.pages.map((plan) => plan.name).join(', ')}` });
  for (const plan of asked(data)) {
    const page = pageNamed(plan.name);
    if (!page) {
      findings.push({ page: plan.name, what: 'the page is missing' });
      continue;
    }
    await figma.setCurrentPageAsync(page);
    const count = { name: plan.name, sections: 0, cells: 0 };
    pages.push(count);
    const within = (section: string): Off => (what) => findings.push({ page: plan.name, section, what });
    for (const extra of page.children.filter((node) => node.type === 'SECTION' && !data.items.some((item) => item.set === node.name))) within(extra.name)('the section is no component of the plan');
    for (const loose of page.children.filter((node) => node.type === 'COMPONENT_SET')) within(loose.name)('the set stands outside a section');
    for (const item of data.items) {
      const off = within(item.set);
      const section = named(page.children, 'SECTION', item.set);
      if (!section) {
        off('the section is missing');
        continue;
      }
      count.sections += 1;
      if (named(section.children, 'TEXT', 'heading')?.characters !== item.set) off('the heading is missing');
      readLinks(data, plan, item.set, section, off);
      const cells = await readCells(plan, item, section, mode, off);
      count.cells += cells.reduce((sum, row) => sum + row.filter(Boolean).length, 0);
      readLines(plan, item.states, section, cells, off);
    }
  }
  return { pages, findings };
}

export async function structureLibrary(data: StructureData): Promise<Structured> {
  if (!data.check) await draw(data);
  return { drawn: !data.check, ...(await read(data)) };
}
