import { ProblemCatalog } from '../problemCatalog';
import type { LibraryContentPort } from './library';

const blind75Ids = new Set(ProblemCatalog.getAll().map((p) => p.id));

export function collectionRows(content: LibraryContentPort, name: string) {
  if (name === 'Algorithms' || name === 'All Topics') return content.rows;
  if (name === 'Blind 75') {
    return content.rows.filter((row) => blind75Ids.has(row.id));
  }
  if (name === 'NeetCode 150') {
    const rows = new Map(content.rows.map((row) => [row.id, row]));
    return content.studyPlan.flatMap(({ id }) => rows.get(id) ?? []);
  }
  const matches = new Set(content.studyPlan.filter((entry) => entry.group === name || entry.topics.includes(name)).map(({ id }) => id));
  return content.rows.filter((row) => matches.has(row.id) || content.problem(row.id)?.topics.includes(name)).sort((a, b) => a.number - b.number);
}
