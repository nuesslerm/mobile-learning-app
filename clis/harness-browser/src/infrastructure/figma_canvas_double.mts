// A Figma canvas double for the builder's test: nodes keep what the script sets, text is 0.5 em a character wide plus
// its letter spacing, and only Inter's and SF Pro's own style names load.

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
  textAutoResize?: string;
  appendChild(child: DoubleNode): void;
  remove(): void;
  resize(width: number, height: number): void;
  rescale(scale: number): void;
  createInstance(): DoubleNode;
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
      self.resize(self.width * scale, self.height * scale);
    },
    createInstance() {
      const instance = node('INSTANCE');
      instance.name = self.name;
      instance.resize(self.width, self.height);
      return instance;
    },
  };
  return self;
}

function text(): DoubleNode {
  const self = node('TEXT');
  Object.defineProperty(self, 'width', { get: () => (self.textAutoResize === 'HEIGHT' ? 0 : (self.characters ?? '').length * ((self.fontSize ?? 0) * 0.5 + (self.letterSpacing?.value ?? 0))), set: () => undefined });
  return self;
}

function drawn(from: DoubleNode): unknown {
  const { parent: _parent, appendChild: _append, remove: _remove, resize: _resize, rescale: _rescale, createInstance: _instance, children, ...own } = from;
  return { ...own, width: from.width, children: children.map(drawn) };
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
