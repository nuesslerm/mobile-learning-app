// The script `wf design refresh` writes: a file keeps an instance on the version of its component that was imported when
// it was placed. Importing the component again gives the published version, under an id of its own when that is newer.

interface RefreshNode {
  id: string;
  type: string;
  name: string;
  parent: RefreshNode | null;
  children: RefreshNode[];
  key: string;
  remote: boolean;
  loadAsync(): Promise<void>;
  findAll(wanted: (node: RefreshNode) => boolean): RefreshNode[];
  getMainComponentAsync(): Promise<RefreshNode | null>;
  swapComponent(component: RefreshNode): void;
}

declare const figma: {
  root: RefreshNode;
  importComponentByKeyAsync(key: string): Promise<RefreshNode>;
};

// An instance inside another one belongs to the component around it and changes with it.
function inside(node: RefreshNode): boolean {
  for (let at = node.parent; at; at = at.parent) if (at.type === 'INSTANCE') return true;
  return false;
}

const called = (main: RefreshNode) => (main.parent?.type === 'COMPONENT_SET' ? `${main.parent.name} · ${main.name}` : main.name);

export async function refreshInstances({ check }: { check: boolean }) {
  const published = new Map<string, RefreshNode | string>();
  const newest = async (key: string) => {
    const known = published.get(key) ?? (await figma.importComponentByKeyAsync(key).catch((error: unknown) => String(error instanceof Error ? error.message : error)));
    published.set(key, known);
    return known;
  };
  const swapped: Record<string, number> = {};
  const [old, unavailable]: object[][] = [[], []];
  let instances = 0;
  for (const page of figma.root.children) {
    await page.loadAsync();
    for (const instance of page.findAll((node) => node.type === 'INSTANCE' && !inside(node))) {
      const main = await instance.getMainComponentAsync();
      if (!main?.remote) continue;
      instances += 1;
      const at = { page: page.name, id: instance.id, name: instance.name, component: called(main) };
      const now = await newest(main.key);
      if (typeof now === 'string') {
        unavailable.push({ ...at, why: now });
        continue;
      }
      if (main.id === now.id) continue;
      if (!check) instance.swapComponent(now);
      if ((await instance.getMainComponentAsync())?.id === now.id) swapped[at.component] = (swapped[at.component] ?? 0) + 1;
      else old.push(at);
    }
  }
  return { check, instances, components: published.size, swapped, old, unavailable };
}
