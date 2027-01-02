// A Figma canvas double for the builder's test: nodes keep what the script sets, text is 0.5 em a character wide plus
// its letter spacing and one line height tall, only Inter's and SF Pro's own style names load, and a frame or component
// switched to auto-layout lays its boxes out in a line whenever a layout value or a size is set (a component set does
// not: its wrapping is not modelled). A component published to its library is imported as it was when it was published.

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
  textAlignHorizontal?: string;
  visible: boolean;
  fills?: unknown;
  strokes?: unknown;
  effects?: unknown;
  explicitVariableModes?: Record<string, string>;
  boundVariables?: Record<string, unknown>;
  layoutMode: string;
  itemSpacing: number;
  paddingTop: number;
  paddingRight: number;
  paddingBottom: number;
  paddingLeft: number;
  primaryAxisAlignItems: string;
  counterAxisAlignItems: string;
  primaryAxisSizingMode: string;
  counterAxisSizingMode: string;
  layoutPositioning: string;
  layoutSizingHorizontal: string;
  layoutSizingVertical: string;
  strokesIncludedInLayout: boolean;
  strokeTopWeight?: number;
  strokeRightWeight?: number;
  strokeBottomWeight?: number;
  strokeLeftWeight?: number;
  absoluteBoundingBox: { x: number; y: number; width: number; height: number };
  appendChild(child: DoubleNode): void;
  insertChild(index: number, child: DoubleNode): void;
  remove(): void;
  resize(width: number, height: number): void;
  resizeWithoutConstraints(width: number, height: number): void;
  rescale(scale: number): void;
  createInstance(): DoubleNode;
  detachInstance(): DoubleNode;
  findAll(wanted: (node: DoubleNode) => boolean): DoubleNode[];
  setExplicitVariableModeForCollection(collection: { id: string }, mode: string): void;
  setBoundVariable(field: string, variable: { id: string }): void;
  getMainComponentAsync?(): Promise<DoubleNode>;
  swapComponent?(component: DoubleNode): void;
  key?: string;
  remote?: boolean;
  loadAsync?(): Promise<void>;
  clone(): DoubleNode;
  setReactionsAsync(reactions: unknown[]): Promise<void>;
  reactions?: unknown[];
  componentPropertyDefinitions?: Record<string, { type: string; defaultValue: unknown }>;
  componentPropertyReferences?: { characters?: string; slotContentId?: string };
  addComponentProperty?(name: string, type: string, value: string): string;
  deleteComponentProperty?(id: string): void;
  createSlot(name: string): DoubleNode;
  setSharedPluginData(namespace: string, key: string, value: string): void;
  pluginData?: Record<string, string>;
}

// The spelling of semibold each family lacks, so the builder has to find the one it has.
const MISSING_STYLE: Record<string, string> = { Inter: 'Semibold', 'SF Pro': 'Semi Bold', 'Roboto Mono': 'Semi Bold' };

let made = 0;

const LAYOUT = {
  layoutMode: 'NONE',
  itemSpacing: 0,
  paddingTop: 0,
  paddingRight: 0,
  paddingBottom: 0,
  paddingLeft: 0,
  primaryAxisAlignItems: 'MIN',
  counterAxisAlignItems: 'MIN',
  primaryAxisSizingMode: 'FIXED',
  counterAxisSizingMode: 'FIXED',
  layoutPositioning: 'AUTO',
  layoutSizingHorizontal: 'FIXED',
  layoutSizingVertical: 'FIXED',
  strokesIncludedInLayout: false,
};

const fills = (kid: DoubleNode, side: 'width' | 'height') => (side === 'width' ? kid.layoutSizingHorizontal : kid.layoutSizingVertical) === 'FILL';
const lead = (free: number, how: string) => (how === 'CENTER' ? free / 2 : how === 'MAX' ? free : 0);

// What a frame keeps free around its content: at the start of each axis, and in all. A stroke counted in the layout is room its content
// never has, like padding.
function insets(frame: DoubleNode) {
  const inked = (weight: number | undefined) => (frame.strokesIncludedInLayout ? (weight ?? 0) : 0);
  const before = { width: frame.paddingLeft + inked(frame.strokeLeftWeight), height: frame.paddingTop + inked(frame.strokeTopWeight) };
  const pads = { width: before.width + frame.paddingRight + inked(frame.strokeRightWeight), height: before.height + frame.paddingBottom + inked(frame.strokeBottomWeight) };
  return { before, pads };
}

// Whether a frame takes this side from its content, and whether its parent sets it instead.
const grows = (frame: DoubleNode, side: 'width' | 'height') => frame.layoutMode !== 'NONE' && (side === (frame.layoutMode === 'HORIZONTAL' ? 'width' : 'height') ? frame.primaryAxisSizingMode : frame.counterAxisSizingMode) === 'AUTO';
const stretched = (frame: DoubleNode, side: 'width' | 'height') => fills(frame, side) && !!frame.parent && frame.parent.layoutMode !== 'NONE' && !grows(frame.parent, side);

// Sets the size of a frame that hugs along its line. One placed by pins keeps its middle where it was, as the canvas does.
function hug(frame: DoubleNode, main: 'width' | 'height', at: 'x' | 'y', content: number): void {
  if (frame.parent?.layoutMode === 'NONE') frame[at] += (frame[main] - content) / 2;
  frame[main] = content;
}

// Auto-layout as the canvas does it, as far as the builder uses it: boxes in a line with a gap inside the padding, a
// box that fills taking the room left, a frame that hugs taking its content's size.
function settle(frame: DoubleNode): void {
  if (frame.layoutMode === 'NONE' || !['FRAME', 'COMPONENT', 'SLOT'].includes(frame.type)) return;
  const kids = frame.children.filter((kid) => kid.layoutPositioning !== 'ABSOLUTE');
  if (!kids.length) return;
  const row = frame.layoutMode === 'HORIZONTAL';
  const [main, cross, at, over] = row ? (['width', 'height', 'x', 'y'] as const) : (['height', 'width', 'y', 'x'] as const);
  const { before, pads } = insets(frame);
  const between = frame.primaryAxisAlignItems === 'SPACE_BETWEEN' && kids.length > 1;
  const gaps = between ? 0 : frame.itemSpacing * (kids.length - 1);
  // A box that fills a hugging one and hugs itself holds it at its content's size.
  const stiff = kids.filter((kid) => !fills(kid, main) || (grows(frame, main) && grows(kid, main)));
  const taken = stiff.reduce((sum, kid) => sum + kid[main], 0);
  if (grows(frame, main) && !stretched(frame, main) && stiff.length === kids.length) hug(frame, main, at, taken + gaps + pads[main]);
  if (grows(frame, cross) && !stretched(frame, cross) && kids.every((kid) => !fills(kid, cross) || grows(kid, cross))) frame[cross] = Math.max(...kids.map((kid) => kid[cross])) + pads[cross];
  for (const kid of kids) {
    if (!stiff.includes(kid)) kid[main] = (frame[main] - pads[main] - taken - gaps) / (kids.length - stiff.length);
    if (fills(kid, cross)) kid[cross] = frame[cross] - pads[cross];
    if (fills(kid, main) || fills(kid, cross)) settle(kid);
  }
  const spare = frame[main] - pads[main] - gaps - kids.reduce((sum, kid) => sum + kid[main], 0);
  let cursor = before[main] + (between ? 0 : lead(spare, frame.primaryAxisAlignItems));
  for (const kid of kids) {
    kid[at] = cursor;
    kid[over] = before[cross] + lead(frame[cross] - pads[cross] - kid[cross], frame.counterAxisAlignItems);
    cursor += kid[main] + (between ? spare / (kids.length - 1) : frame.itemSpacing);
  }
}

// A paint newly bound to a variable is drawn at that variable's alpha in the first mode, as the canvas does; an opacity
// set on a paint already bound to it stays.
const variables = new Map<string, DoubleVariable>();
const variableOf = (one: unknown): string | undefined => (one as { boundVariables?: { color?: { id?: string } } } | undefined)?.boundVariables?.color?.id;
function alphaOf(id: string): number | undefined {
  const [value] = Object.values(variables.get(id)?.valuesByMode ?? {}) as { a?: number; type?: string; id?: string }[];
  return value?.type === 'VARIABLE_ALIAS' && value.id ? alphaOf(value.id) : value?.a;
}
function settled(one: unknown, was: unknown): unknown {
  const id = variableOf(one);
  const alpha = id === undefined || id === variableOf(was) ? undefined : alphaOf(id);
  return alpha === undefined ? one : { ...(one as object), opacity: alpha };
}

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
    ...LAYOUT,
    get absoluteBoundingBox() {
      const from = self.parent && self.parent.type !== 'PAGE' ? self.parent.absoluteBoundingBox : { x: 0, y: 0 };
      return { x: from.x + self.x, y: from.y + self.y, width: self.width, height: self.height };
    },
    appendChild(child) {
      child.remove();
      child.parent = self;
      self.children.push(child);
    },
    insertChild(index, child) {
      child.remove();
      child.parent = self;
      self.children.splice(index, 0, child);
    },
    remove() {
      if (self.parent) self.parent.children = self.parent.children.filter((other) => other !== self);
      self.parent = null;
    },
    resize(width, height) {
      self.width = width;
      self.height = height;
      relaid();
    },
    resizeWithoutConstraints(width, height) {
      self.resize(width, height);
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
      made.swapComponent = (component) => {
        made.getMainComponentAsync = async () => component;
        made.fills = component.fills;
      };
      return made;
    },
    clone() {
      return copy(self, self.type);
    },
    async setReactionsAsync(reactions) {
      self.reactions = reactions;
    },
    setSharedPluginData(namespace, key, value) {
      self.pluginData = { ...self.pluginData, [`${namespace}/${key}`]: value };
    },
    detachInstance() {
      self.type = 'FRAME';
      return self;
    },
    createSlot(name) {
      const slot = node('SLOT');
      slot.name = name;
      self.appendChild(slot);
      const owner = self.parent?.type === 'COMPONENT_SET' ? self.parent : self;
      const id = `Slot#${made}:0`;
      owner.componentPropertyDefinitions = { ...owner.componentPropertyDefinitions, [id]: { type: 'SLOT', defaultValue: null } };
      slot.componentPropertyReferences = { slotContentId: id };
      return slot;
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
  // A layout value shows among the node's own once the script has set it.
  const laid: Record<string, unknown> = { ...LAYOUT };
  const relaid = () => {
    for (let frame: DoubleNode | null = self; frame; frame = frame.parent) settle(frame);
  };
  const held = (key: string, shown: boolean) =>
    Object.defineProperty(self, key, {
      configurable: true,
      enumerable: shown,
      get: () => laid[key],
      set: (value: unknown) => {
        if (key === 'strokesIncludedInLayout' && laid.layoutMode === 'NONE') throw new Error('strokes count only in an auto-layout frame');
        if (value === 'FILL' && (self.parent?.layoutMode ?? 'NONE') === 'NONE') throw new Error('a box fills only inside an auto-layout frame');
        // The canvas makes a frame hug along its line when auto-layout is first switched on.
        if (key === 'layoutMode' && laid.layoutMode === 'NONE' && value !== 'NONE') laid.primaryAxisSizingMode = 'AUTO';
        laid[key] = value;
        if (!shown) held(key, true);
        relaid();
      },
    });
  for (const key of Object.keys(LAYOUT)) held(key, false);
  for (const key of ['fills', 'strokes'] as const) {
    let kept: unknown;
    Object.defineProperty(self, key, {
      configurable: true,
      enumerable: true,
      get: () => kept,
      set: (value: unknown) => {
        kept = Array.isArray(value) ? value.map((one, at) => settled(one, Array.isArray(kept) ? kept[at] : undefined)) : value;
      },
    });
  }
  return self;
}

// A copy with plain sizes, the way an instance stands apart from the component it shows.
function copy(from: DoubleNode, type: string): DoubleNode {
  const made = node(type);
  [made.name, made.x, made.y, made.fills, made.textAutoResize, made.visible] = [from.name, from.x, from.y, from.fills, from.textAutoResize, from.visible];
  if (from.characters !== undefined) made.characters = from.characters;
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
  Object.defineProperty(self, 'width', { get: () => (self.textAutoResize === 'WIDTH_AND_HEIGHT' ? (self.characters ?? '').length * ((self.fontSize ?? 0) * 0.5 + (self.letterSpacing?.value ?? 0)) : fixed), set: (width: number) => { fixed = width; } });
  return self;
}

function drawn(from: DoubleNode): unknown {
  const { parent: _parent, appendChild: _append, insertChild: _insert, remove: _remove, resize: _resize, resizeWithoutConstraints: _free, rescale: _rescale, createInstance: _instance, clone: _clone, setReactionsAsync: _react, setSharedPluginData: _data, detachInstance: _detach, createSlot: _slot, findAll: _find, setExplicitVariableModeForCollection: _mode, setBoundVariable: _bind, getMainComponentAsync: _main, addComponentProperty: _add, deleteComponentProperty: _drop, swapComponent: _swap, loadAsync: _load, absoluteBoundingBox: _box, children, ...own } = from;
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
      variables.set(self.id, self);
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
  const library = new Map<string, DoubleNode>();
  const figma = {
    root,
    mixed: Symbol('mixed'),
    variables: stored.api,
    createPage: () => {
      const page = node('PAGE');
      page.loadAsync = async () => undefined;
      root.appendChild(page);
      return page;
    },
    setCurrentPageAsync: async () => undefined,
    loadFontAsync: async (font: { family: string; style: string }) => {
      const missing = MISSING_STYLE[font.family];
      if (!missing || font.style === missing) throw new Error('no such font');
    },
    createFrame: () => node('FRAME'),
    createSection: () => node('SECTION'),
    createRectangle: () => node('RECTANGLE'),
    createComponent: () => node('COMPONENT'),
    createText: text,
    importComponentByKeyAsync: async (key: string) => {
      const published = library.get(key);
      if (!published) throw new Error(`Component with key "${key}" not found`);
      return published;
    },
    // Each shape becomes a vector painted with its own `rgb()` fill and stroke, or the root's where it names none,
    // at the colour's alpha times the shape's own `fill-opacity` or `stroke-opacity`.
    // The frame around them carries a white fill that is switched off, as the canvas makes it.
    createNodeFromSvg: (svg: string) => {
      const icon = node('FRAME');
      icon.fills = [{ type: 'SOLID', visible: false, color: { r: 1, g: 1, b: 1 }, opacity: 1 }];
      icon.resize(Number(/width="(\d+)"/.exec(svg)?.[1] ?? 0), Number(/height="(\d+)"/.exec(svg)?.[1] ?? 0));
      const [root = '', ...shapes] = svg.match(/<[a-z][^>]*>/g) ?? [];
      const solid = (shape: string, name: string) => {
        const named = (tag: string) => new RegExp(` ${name}="([^"]*)"`).exec(tag)?.[1];
        const rgb = /rgba?\((\d+), (\d+), (\d+)(?:, ([\d.]+))?/.exec(named(shape) ?? named(root) ?? '');
        const opacity = Number(rgb?.[4] ?? 1) * Number(new RegExp(` ${name}-opacity="([^"]*)"`).exec(shape)?.[1] ?? 1);
        return rgb ? [{ type: 'SOLID', color: { r: Number(rgb[1]) / 255, g: Number(rgb[2]) / 255, b: Number(rgb[3]) / 255 }, opacity }] : [];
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
      set.componentPropertyDefinitions = {};
      set.addComponentProperty = (name, type, value) => {
        made += 1;
        const id = `${name}#${made}:0`;
        Object.assign(set.componentPropertyDefinitions ?? {}, { [id]: { type, defaultValue: value } });
        return id;
      };
      set.deleteComponentProperty = (id) => {
        delete set.componentPropertyDefinitions?.[id];
      };
      for (const variant of nodes) {
        set.componentPropertyDefinitions = { ...variant.componentPropertyDefinitions, ...set.componentPropertyDefinitions };
        set.appendChild(variant);
      }
      parent.appendChild(set);
      return set;
    },
  };
  const publish = (key: string, component: DoubleNode, set?: string) => {
    const version = Object.assign(copy(component, 'COMPONENT'), { key, remote: true });
    if (set) Object.assign(node('COMPONENT_SET'), { name: set }).appendChild(version);
    library.set(key, version);
  };
  return { figma, publish, withdraw: (key: string) => library.delete(key), pages: () => root.children.map(drawn), variables: stored.read };
}
