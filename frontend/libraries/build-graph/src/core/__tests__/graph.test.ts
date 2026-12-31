import { expect, it } from 'vitest';

import { fileReaders, packageReaders, type Graph, type Target } from '../graph.ts';

const target = (id: string, files: number[], packages: number[]): Target => ({ id, files, packages, command: '', outputs: [], dependsOn: [], metadata: {}, runtime: [], builds: [], nested: [] });
const graph: Graph = {
  files: ['a.ts', 'shared.ts'],
  packages: ['npm:react'],
  targets: [target('a:test', [0, 1], []), target('b:test', [1], [0])],
};

it('Given targets that share a file, When its readers are asked for, Then every target that names it is listed and no other', () => {
  expect(fileReaders(graph, 'a.ts')).toEqual(['a:test']);
  expect(fileReaders(graph, 'shared.ts')).toEqual(['a:test', 'b:test']);
  expect(fileReaders(graph, 'README.md')).toEqual([]);
});

it('Given an installed package, When its readers are asked for, Then the targets that use it are listed', () => {
  expect(packageReaders(graph, 'react')).toEqual(['b:test']);
  expect(packageReaders(graph, 'expo')).toEqual([]);
});
