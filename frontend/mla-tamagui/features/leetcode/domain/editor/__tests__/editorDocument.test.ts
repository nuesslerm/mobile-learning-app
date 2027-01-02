import { describe, expect, it, vi } from 'vitest';

import { createEditorDocument } from '../editorDocument';

describe('the problem editor document', () => {
  it('given the editor is starting, when the native input types before blur, then the WebView buffer stays unchanged until the input hands it over', () => {
    // Given
    const document = createEditorDocument('python3', 'return ');
    const change = vi.fn();
    document.subscribe(change);

    // When
    document.setText('return 3', 'startup');

    // Then
    expect(document.getSnapshot()).toEqual({ language: 'python3', text: 'return 3', webViewText: 'return ' });
    expect(change).toHaveBeenLastCalledWith('startup');

    document.setText('return 3', 'screen');
    expect(document.getSnapshot().webViewText).toBe('return 3');
    expect(change).toHaveBeenLastCalledWith('screen');
  });

  it('given page input and a later language switch, when the document is read, then each event carries its origin and an atomic snapshot', () => {
    // Given
    const document = createEditorDocument<'python3' | 'javascript'>('python3', '');
    const change = vi.fn((origin: string) => [origin, document.getSnapshot()]);
    const unsubscribe = document.subscribe(change);

    // When
    document.setText('r', 'page');
    document.setText('return ', 'page');
    document.setDocument('javascript', 'return null;');
    unsubscribe();
    document.setText('', 'screen');

    // Then
    expect(change.mock.results.map(({ value }) => value)).toEqual([
      ['page', { language: 'python3', text: 'r', webViewText: 'r' }],
      ['page', { language: 'python3', text: 'return ', webViewText: 'return ' }],
      ['screen', { language: 'javascript', text: 'return null;', webViewText: 'return null;' }],
    ]);
  });
});
