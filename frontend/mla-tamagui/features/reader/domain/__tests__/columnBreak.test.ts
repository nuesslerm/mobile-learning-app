import { expect, it } from 'vitest';

import { columnBreak } from '../columnBreak';

function section(step: string, count: number) {
  return { step, lines: Array<string>(count).fill('pass'), highlighted: [] };
}

it('Given a long first function, When splitting a spread, Then keep the other two helpers together', () => {
  const code = [section('scan', 30), section('extend', 8), section('find', 12)];
  expect(columnBreak(code)).toBe(1);
});

it('Given a collapsed first helper, When balancing columns, Then count only its visible fold', () => {
  const code = [section('scan', 30), section('extend', 8), section('find', 12)];
  expect(columnBreak(code, ['extend', 'find'])).toBe(2);
});

it('Given one function, When the reader opens, Then all its lines stay together', () => {
  expect(columnBreak([section('find', 40)])).toBe(1);
  expect(columnBreak([])).toBe(0);
});
