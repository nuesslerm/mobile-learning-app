import { must } from './kit.mts';
import { pageWindow } from './pages.mts';

const cases = [
  [[5, 10, 5], [3, 4, 5, 6, 7]], [[1, 10, 5], [1, 2, 3, 4, 5]], [[10, 10, 5], [6, 7, 8, 9, 10]], [[9, 10, 5], [6, 7, 8, 9, 10]],
  [[2, 3, 5], [1, 2, 3]], [[3, 3, 5], [1, 2, 3]], [[5, 10, 4], [4, 5, 6, 7]], [[10, 10, 4], [7, 8, 9, 10]], [[99, 10, 3], [8, 9, 10]],
  [[-4, 10, 3], [1, 2, 3]], [[1, 0, 5], []], [[1, 1, 1], [1]], [[7, 10, 1], [7]],
];
for (const [input, wanted] of cases) {
  const got = JSON.stringify(pageWindow(...input));
  must(`pageWindow(${input}) is ${got}, not ${JSON.stringify(wanted)}`, got === JSON.stringify(wanted));
}
