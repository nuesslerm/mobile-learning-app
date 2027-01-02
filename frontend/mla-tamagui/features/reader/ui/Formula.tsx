import { createElement, useCallback } from 'react';
import temml from 'temml';

import type { FormulaContent as Props } from './formulaContent';

function wrapRows(host: HTMLDivElement) {
  const math = host.querySelector('math');
  if (!math || math.children.length < 2) return;
  // Moving nodes changes the live collection, so snapshot every term first.
  const rows = Array.from(math.children).map((row) => {
    const part = math.cloneNode(false) as MathMLElement;
    part.append(row);
    return part;
  });
  const lines = document.createElement('div');
  Object.assign(lines.style, {
    display: 'flex',
    flexWrap: 'wrap',
    alignItems: 'baseline',
    gap: '3px',
  });
  lines.append(...rows);
  host.replaceChildren(lines);
}

function Expression({ expression, fallback, compact, offset = 0 }: Pick<Props, 'expression' | 'fallback' | 'compact' | 'offset'>) {
  const block = useCallback(
    (host: HTMLDivElement | null) => {
      if (!host) return;
      let width = 0;
      function fit(node: HTMLDivElement) {
        if (node.clientWidth === width) return;
        width = node.clientWidth;
        const size = (compact ? 16 : 18) + offset;
        node.style.fontSize = size + 'px';
        const options = {
          trust: false,
          throwOnError: false,
          maxExpand: 128,
          maxSize: [6, 6] as [number, number],
        };
        temml.render(expression, node, { ...options, displayMode: true });
        if (node.scrollWidth > width) {
          node.style.fontSize = Math.max(14, Math.floor((size * width) / node.scrollWidth)) + 'px';
        }
        if (node.scrollWidth > width) {
          temml.render(expression, node, { ...options, wrap: 'tex' });
          wrapRows(node);
        }
        if (node.querySelector('.temml-error') || node.scrollWidth > width) node.textContent = fallback;
      }
      fit(host);
      const observer = new ResizeObserver(() => fit(host));
      observer.observe(host);
      return () => observer.disconnect();
    },
    [compact, expression, fallback, offset]
  );

  return createElement('div', {
    ref: block,
    style: {
      width: '100%',
      boxSizing: 'border-box',
      paddingBlock: compact ? 2 : 6,
      overflowWrap: 'anywhere',
      color: 'inherit',
    },
  });
}

export default function Formula({ expression, fallback, symbols, compact, termsOnly, offset = 0 }: Props) {
  return createElement(
    'div',
    { style: { color: '#f1f5fc' } },
    !termsOnly && createElement(Expression, { expression, fallback, compact, offset }),
    ...staticRows(symbols, offset)
  );
}

function staticRows(symbols: Props['symbols'], offset: number) {
  return (symbols ?? []).map((term, i) =>
    createElement(
      'div',
      {
        key: i,
        style: {
          display: 'flex',
          alignItems: 'center',
          gap: 14,
          borderTop: '1px solid #334057',
          padding: '7px 0',
          font: 16 + offset + 'px system-ui',
          overflowWrap: 'anywhere',
        },
      },
      createElement(
        'div',
        { style: { flex: '0 0 34%', minWidth: 0, color: '#98efdc' } },
        createElement(Expression, {
          expression: term.expression,
          fallback: term.label,
          compact: true,
          offset,
        })
      ),
      createElement('span', null, term.meaning)
    )
  );
}
