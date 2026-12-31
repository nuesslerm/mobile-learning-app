// The script `wf figma tokens` writes: it makes the three token collections hold the code's tokens and nothing else,
// gives the Skin collection each colour every skin's theme names, following the skin's own in its mode, and binds each
// gap, padding, corner radius and font size of one page that equals a token to that token's variable.

interface TokenGroup {
  collection: string;
  use: string;
  scopes: string[];
  tokens: [string, number][];
}

interface TokenData {
  page: string;
  groups: TokenGroup[];
}

interface TokenVariable {
  id: string;
  name: string;
  resolvedType: string;
  variableCollectionId: string;
  valuesByMode: Record<string, unknown>;
  scopes: string[];
  setValueForMode(mode: string, value: unknown): void;
  remove(): void;
}

interface TokenCollection {
  id: string;
  name: string;
  modes: { modeId: string; name: string }[];
  renameMode(mode: string, name: string): void;
}

interface BoundNode {
  type: string;
  name: string;
  width: number;
  height: number;
  children?: BoundNode[];
  boundVariables?: Record<string, { id: string } | undefined>;
  setBoundVariable(field: string, variable: TokenVariable): void;
  [field: string]: unknown;
}

declare const figma: {
  root: { children: BoundNode[] };
  mixed: unknown;
  setCurrentPageAsync(page: BoundNode): Promise<void>;
  loadFontAsync(font: unknown): Promise<void>;
  variables: {
    getLocalVariableCollectionsAsync(): Promise<TokenCollection[]>;
    getLocalVariablesAsync(): Promise<TokenVariable[]>;
    createVariableCollection(name: string): TokenCollection;
    createVariable(name: string, collection: TokenCollection, type: 'FLOAT' | 'COLOR'): TokenVariable;
    createVariableAlias(variable: TokenVariable): unknown;
  };
};

const MODE = 'Value';
const SCHEMES = 'Scheme';
const SKINS = 'Skin';
const CORNERS = ['topLeftRadius', 'topRightRadius', 'bottomRightRadius', 'bottomLeftRadius'];
const PADDING = ['paddingLeft', 'paddingRight', 'paddingTop', 'paddingBottom'];

export async function syncTokens(data: TokenData) {
  const all = await figma.variables.getLocalVariablesAsync();
  const found = await figma.variables.getLocalVariableCollectionsAsync();
  const byValue: Record<string, Map<number, TokenVariable>> = {};
  const collections = [];
  for (const group of data.groups) {
    const collection = found.find((one) => one.name === group.collection) ?? figma.variables.createVariableCollection(group.collection);
    const mode = collection.modes[0].modeId;
    if (collection.modes[0].name !== MODE) collection.renameMode(mode, MODE);
    const wanted = new Map(group.tokens);
    const held = all.filter((one) => one.variableCollectionId === collection.id);
    const kept = held.filter((one) => one.resolvedType === 'FLOAT' && wanted.has(one.name));
    const removed = held.filter((one) => !kept.includes(one)).map((one) => {
      one.remove();
      return one.name;
    });
    const [created, changed]: string[][] = [[], []];
    const values = new Map<number, TokenVariable>();
    for (const [name, value] of group.tokens) {
      const before = kept.find((one) => one.name === name);
      const variable = before ?? figma.variables.createVariable(name, collection, 'FLOAT');
      if (!before) created.push(name);
      else if (before.valuesByMode[mode] !== value) changed.push(name);
      variable.setValueForMode(mode, value);
      variable.scopes = group.scopes;
      if (!values.has(value)) values.set(value, variable);
    }
    byValue[group.use] = values;
    collections.push({ collection: group.collection, variables: group.tokens.length, created, changed, removed });
  }

  // A skin's colours are `<skin>/<name>` in Scheme; one no swatch names is `<skin>/unnamed/…` and stays the skin's own.
  const skin: { variables: number; created: string[]; partial: string[] } = { variables: 0, created: [], partial: [] };
  const [scheme, skins] = [SCHEMES, SKINS].map((name) => found.find((one) => one.name === name));
  if (scheme && skins) {
    const own = all.filter((one) => one.variableCollectionId === scheme.id);
    const held = all.filter((one) => one.variableCollectionId === skins.id);
    const names = new Set(own.map((one) => one.name.slice(one.name.indexOf('/') + 1)).filter((name) => !name.startsWith('unnamed/')));
    for (const name of names) {
      const sources = skins.modes.map((mode) => own.find((one) => one.name === `${mode.name}/${name}`));
      if (sources.some((source) => !source)) {
        skin.partial.push(name);
        continue;
      }
      const before = held.find((one) => one.name === name && one.resolvedType === 'COLOR');
      const variable = before ?? figma.variables.createVariable(name, skins, 'COLOR');
      if (!before) skin.created.push(name);
      skins.modes.forEach((mode, at) => variable.setValueForMode(mode.modeId, figma.variables.createVariableAlias(sources[at] as TokenVariable)));
      skin.variables += 1;
    }
  }

  const page = figma.root.children.find((candidate) => candidate.name === data.page);
  if (!page) throw new Error(`no page named ${data.page}`);
  await figma.setCurrentPageAsync(page);
  let [bound, newly] = [0, 0];
  const offToken: Record<string, Record<string, number>> = {};
  const resized: string[] = [];
  const bind = (node: BoundNode, field: string, use: string) => {
    const value = node[field];
    if (typeof value !== 'number' || value === 0) return;
    const variable = byValue[use]?.get(value);
    if (!variable) {
      const counts = (offToken[use] ??= {});
      counts[String(value)] = (counts[String(value)] ?? 0) + 1;
      return;
    }
    bound += 1;
    if (node.boundVariables?.[field]?.id === variable.id) return;
    const before = [node.width, node.height];
    node.setBoundVariable(field, variable);
    newly += 1;
    if (node.width !== before[0] || node.height !== before[1]) resized.push(node.name);
  };
  // An instance is left as its component draws it: a binding there would be an override.
  const walk = async (node: BoundNode): Promise<void> => {
    if (node.type === 'INSTANCE') return;
    for (const corner of CORNERS) bind(node, corner, 'radius');
    if (node.layoutMode === 'HORIZONTAL' || node.layoutMode === 'VERTICAL') {
      if (node.primaryAxisAlignItems !== 'SPACE_BETWEEN') bind(node, 'itemSpacing', 'space');
      for (const side of PADDING) bind(node, side, 'space');
    }
    if (node.type === 'TEXT' && node.fontName !== figma.mixed && node.fontSize !== figma.mixed) {
      await figma.loadFontAsync(node.fontName);
      bind(node, 'fontSize', 'size');
    }
    for (const child of node.children ?? []) await walk(child);
  };
  for (const child of page.children ?? []) await walk(child);
  return { collections, skin, page: data.page, bound, newly, offToken, resized };
}
