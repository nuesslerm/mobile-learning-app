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
  strokes?: unknown;
  effects?: unknown;
  explicitVariableModes?: Record<string, string>;
  boundVariables?: Record<string, unknown>;
  absoluteBoundingBox: { x: number; y: number; width: number; height: number };
  appendChild(child: DoubleNode): void;
  remove(): void;
  resize(width: number, height: number): void;
  rescale(scale: number): void;
  createInstance(): DoubleNode;
  detachInstance(): DoubleNode;
  findAll(wanted: (node: DoubleNode) => boolean): DoubleNode[];
  setExplicitVariableModeForCollection(collection: { id: string }, mode: string): void;
  setBoundVariable(field: string, variable: { id: string }): void;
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
    setExplicitVariableModeForCollection(collection, mode) {
      self.explicitVariableModes = { ...self.explicitVariableModes, [collection.id]: mode };
    },
    setBoundVariable(field, variable) {
      self.boundVariables = { ...self.boundVariables, [field]: { type: 'VARIABLE_ALIAS', id: variable.id } };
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
  let [fixed, tall] = [0, 0];
  self.resize = (width, height) => {
    [fixed, tall] = [width, height];
  };
  Object.defineProperty(self, 'height', { get: () => (self.textAutoResize === 'NONE' ? tall : (self.lineHeight?.value ?? 0)), set: () => undefined });
  Object.defineProperty(self, 'width', { get: () => (self.textAutoResize === 'WIDTH_AND_HEIGHT' ? (self.characters ?? '').length * ((self.fontSize ?? 0) * 0.5 + (self.letterSpacing?.value ?? 0)) : fixed), set: () => undefined });
  return self;
}

function drawn(from: DoubleNode): unknown {
  const { parent: _parent, appendChild: _append, remove: _remove, resize: _resize, rescale: _rescale, createInstance: _instance, detachInstance: _detach, findAll: _find, setExplicitVariableModeForCollection: _mode, setBoundVariable: _bind, getMainComponentAsync: _main, absoluteBoundingBox: _box, children, ...own } = from;
  return { ...own, width: from.width, height: from.height, children: children.map(drawn) };
}

interface DoubleVariable {
  id: string;
  name: string;
  resolvedType: string;
  variableCollectionId: string;
  valuesByMode: Record<string, unknown>;
  scopes: string[];
  setValueForMode(mode: string, value: unknown): void;
  remove(): void;
}

interface DoubleCollection {
  id: string;
  name: string;
  modes: { modeId: string; name: string }[];
  addMode(name: string): string;
  renameMode(mode: string, name: string): void;
}

// Variable collections as a file keeps them: a new one has one mode, and a value is held per mode.
function variableStore() {
  const collections: DoubleCollection[] = [];
  const held: DoubleVariable[] = [];
  let created = 0;
  const bound = (paint: object, field: string, variable: DoubleVariable) => ({ ...paint, boundVariables: { [field]: { type: 'VARIABLE_ALIAS', id: variable.id } } });
  const api = {
    getLocalVariableCollectionsAsync: async () => collections,
    getLocalVariablesAsync: async () => held,
    getVariableByIdAsync: async (id: string) => held.find((one) => one.id === id) ?? null,
    getVariableCollectionByIdAsync: async (id: string) => collections.find((one) => one.id === id) ?? null,
    createVariableCollection: (name: string) => {
      const self: DoubleCollection = {
        id: `VariableCollectionId:${collections.length + 1}`,
        name,
        modes: [{ modeId: `${collections.length + 1}:0`, name: 'Mode 1' }],
        addMode: (mode) => {
          const modeId = `${self.id.split(':')[1]}:${self.modes.length}`;
          self.modes.push({ modeId, name: mode });
          return modeId;
        },
        renameMode: (mode, to) => {
          self.modes = self.modes.map((one) => (one.modeId === mode ? { ...one, name: to } : one));
        },
      };
      collections.push(self);
      return self;
    },
    createVariable: (name: string, collection: DoubleCollection, resolvedType: string) => {
      created += 1;
      const self: DoubleVariable = {
        id: `VariableID:${created}`, name, resolvedType, variableCollectionId: collection.id, valuesByMode: {}, scopes: ['ALL_SCOPES'],
        setValueForMode: (mode, value) => { self.valuesByMode[mode] = value; },
        remove: () => { held.splice(held.indexOf(self), 1); },
      };
      held.push(self);
      return self;
    },
    setBoundVariableForPaint: bound,
    setBoundVariableForEffect: bound,
    createVariableAlias: (variable: DoubleVariable) => ({ type: 'VARIABLE_ALIAS', id: variable.id }),
  };
  // Each collection with its values by mode name, the way a reader of the file sees them.
  const read = () =>
    collections.map((collection) => ({
      name: collection.name,
      modes: collection.modes.map((mode) => mode.name),
      variables: held
        .filter((one) => one.variableCollectionId === collection.id)
        .map((one) => ({ id: one.id, name: one.name, type: one.resolvedType, scopes: one.scopes, values: Object.fromEntries(collection.modes.filter((mode) => mode.modeId in one.valuesByMode).map((mode) => [mode.name, one.valuesByMode[mode.modeId]])) })),
    }));
  return { api, read };
}

export function canvasDouble() {
  const root = node('DOCUMENT');
  const stored = variableStore();
  const figma = {
    root,
    mixed: Symbol('mixed'),
    variables: stored.api,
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
    createRectangle: () => node('RECTANGLE'),
    createComponent: () => node('COMPONENT'),
    createText: text,
    // Each shape becomes a vector painted with its own `rgb()` fill and stroke, or the root's where it names none.
    // The frame around them carries a white fill that is switched off, as the canvas makes it.
    createNodeFromSvg: (svg: string) => {
      const icon = node('FRAME');
      icon.fills = [{ type: 'SOLID', visible: false, color: { r: 1, g: 1, b: 1 }, opacity: 1 }];
      icon.resize(Number(/width="(\d+)"/.exec(svg)?.[1] ?? 0), Number(/height="(\d+)"/.exec(svg)?.[1] ?? 0));
      const [root = '', ...shapes] = svg.match(/<[a-z][^>]*>/g) ?? [];
      const solid = (shape: string, name: string) => {
        const named = (tag: string) => new RegExp(` ${name}="([^"]*)"`).exec(tag)?.[1];
        const rgb = /rgba?\((\d+), (\d+), (\d+)/.exec(named(shape) ?? named(root) ?? '');
        return rgb ? [{ type: 'SOLID', color: { r: Number(rgb[1]) / 255, g: Number(rgb[2]) / 255, b: Number(rgb[3]) / 255 }, opacity: 1 }] : [];
      };
      for (const shape of shapes) {
        const vector = node('VECTOR');
        [vector.fills, vector.strokes] = [solid(shape, 'fill'), solid(shape, 'stroke')];
        icon.appendChild(vector);
      }
      return icon;
    },
    combineAsVariants: (nodes: DoubleNode[], parent: DoubleNode) => {
      const set = node('COMPONENT_SET');
      for (const variant of nodes) set.appendChild(variant);
      parent.appendChild(set);
      return set;
    },
  };
  return { figma, pages: () => root.children.map(drawn), variables: stored.read };
}
