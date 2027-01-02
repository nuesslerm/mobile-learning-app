export type Target = {
  id: string;
  command: string;
  outputs: string[];
  dependsOn: unknown[];
  metadata: { tags?: string[]; job?: string; device?: string; tools?: string[] };
  /** Positions in the graph's `files` and `packages`. */
  files: number[];
  packages: number[];
  /** Commands whose output is part of what the target reads. */
  runtime: string[];
  /** Outputs of other targets it reads. */
  builds: string[];
  /** Its own patterns for files of a package inside its folder, which match nothing. */
  nested: string[];
  hash?: string;
};

export type Graph = { files: string[]; packages: string[]; targets: Target[] };

function readersOf(graph: Graph, names: 'files' | 'packages', name: string): string[] {
  const at = graph[names].indexOf(name);
  return at < 0 ? [] : graph.targets.filter((target) => target[names].includes(at)).map((target) => target.id);
}

/** The targets that run again when `file` changes. */
export const fileReaders = (graph: Graph, file: string): string[] => readersOf(graph, 'files', file);

/** The targets that run again when the installed npm package changes. */
export const packageReaders = (graph: Graph, name: string): string[] => readersOf(graph, 'packages', `npm:${name}`);
