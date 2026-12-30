// A Figma canvas double for the builder's test: nodes keep what the script sets, text is 0.5 em a character wide plus
// its letter spacing and one line height tall, and only Inter's and SF Pro's own style names load.

interface DoubleNode {
  id: string;
  type: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  children: DoubleNode[];
  parent: DoubleNode | null;
  constraints?: { horizontal: string; vertical: string };
  characters?: string;
  fontSize?: number;
  letterSpacing?: { unit: string; value: number };
  lineHeight?: { unit: string; value: number };
  textAutoResize?: string;
  visible: boolean;
  fills?: unknown;
  absoluteBoundingBox: { x: number; y: number; width: number; height: number };
  appendChild(child: DoubleNode): void;
  remove(): void;
  resize(width: number, height: number): void;
  rescale(scale: number): void;
  createInstance(): DoubleNode;
  detachInstance(): DoubleNode;
  findAll(wanted: (node: DoubleNode) => boolean): DoubleNode[];
  getMainComponentAsync?(): Promise<DoubleNode>;
}

// The spelling of semibold each family lacks, so the builder has to find the one it has.
const MISSING_STYLE: Record<string, string> = { Inter: 'Semibold', 'SF Pro': 'Semi Bold' };

let made = 0;

function node(type: string): DoubleNode {
  made += 1;
  const self: DoubleNode = {
    id: `1:${made}`,
    type,
    name: '',
    x: 0,
    y: 0,
    width: 100,
    height: 100,
    children: [],
    parent: null,
    visible: true,
    get absoluteBoundingBox() {
      const from = self.parent && self.parent.type !== 'PAGE' ? self.parent.absoluteBoundingBox : { x: 0, y: 0 };
      return { x: from.x + self.x, y: from.y + self.y, width: self.width, height: self.height };
    },
    appendChild(child) {
      child.remove();
      child.parent = self;
      self.children.push(child);
    },
    remove() {
      if (self.parent) self.parent.children = self.parent.children.filter((other) => other !== self);
      self.parent = null;
    },
    resize(width, height) {
      self.width = width;
      self.height = height;
    },
    rescale(scale) {
      // Figma lays auto-width text out again at its new size, in a narrower cut of the system font.
      const relaid = self.type === 'TEXT' && self.textAutoResize === 'WIDTH_AND_HEIGHT' ? 0.875 : 1;
      self.resize(self.width * scale * relaid, self.height * scale);
      for (const child of self.children) {
        [child.x, child.y] = [child.x * scale, child.y * scale];
        child.rescale(scale);
      }
    },
    createInstance() {
      const made = copy(self, 'INSTANCE');
      made.getMainComponentAsync = async () => self;
      return made;
    },
    detachInstance() {
      self.type = 'FRAME';
      return self;
    },
    findAll(wanted) {
      return self.children.flatMap((child) => [...(wanted(child) ? [child] : []), ...child.findAll(wanted)]);
    },
  };
  return self;
}

// A copy with plain sizes, the way an instance stands apart from the component it shows.
function copy(from: DoubleNode, type: string): DoubleNode {
  const made = node(type);
  [made.name, made.x, made.y, made.fills, made.textAutoResize, made.visible] = [from.name, from.x, from.y, from.fills, from.textAutoResize, from.visible];
  made.resize(from.width, from.height);
  for (const child of from.children) made.appendChild(copy(child, child.type));
  return made;
}

function text(): DoubleNode {
  const self = node('TEXT');
  let fixed = 0;
  self.resize = (width) => {
    fixed = width;
  };
  Object.defineProperty(self, 'height', { get: () => self.lineHeight?.value ?? 0, set: () => undefined });
  Object.defineProperty(self, 'width', { get: () => (self.textAutoResize === 'HEIGHT' ? fixed : (self.characters ?? '').length * ((self.fontSize ?? 0) * 0.5 + (self.letterSpacing?.value ?? 0))), set: () => undefined });
  return self;
}

function drawn(from: DoubleNode): unknown {
  const { parent: _parent, appendChild: _append, remove: _remove, resize: _resize, rescale: _rescale, createInstance: _instance, detachInstance: _detach, findAll: _find, getMainComponentAsync: _main, absoluteBoundingBox: _box, children, ...own } = from;
  return { ...own, width: from.width, height: from.height, children: children.map(drawn) };
}

export function canvasDouble() {
  const root = node('DOCUMENT');
  const figma = {
    root,
    createPage: () => {
      const page = node('PAGE');
      root.appendChild(page);
      return page;
    },
    setCurrentPageAsync: async () => undefined,
    loadFontAsync: async (font: { family: string; style: string }) => {
      const missing = MISSING_STYLE[font.family];
      if (!missing || font.style === missing) throw new Error('no such font');
    },
    createFrame: () => node('FRAME'),
    createComponent: () => node('COMPONENT'),
    createText: text,
    createNodeFromSvg: (svg: string) => {
      const icon = node('FRAME');
      icon.resize(Number(/width="(\d+)"/.exec(svg)?.[1] ?? 0), Number(/height="(\d+)"/.exec(svg)?.[1] ?? 0));
      return icon;
    },
    combineAsVariants: (nodes: DoubleNode[], parent: DoubleNode) => {
      const set = node('COMPONENT_SET');
      for (const variant of nodes) set.appendChild(variant);
      parent.appendChild(set);
      return set;
    },
  };
  return { figma, pages: () => root.children.map(drawn) };
}
