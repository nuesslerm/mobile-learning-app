import type { ReactNode } from 'react';
import { createElement } from 'react';
import { Text } from 'react-native-web';

import type { StubOf } from './types';

// Renders the markdown source as plain text.
const Markdown = (props: { testID?: string; children?: ReactNode }) => createElement(Text, { testID: props.testID }, props.children);
Markdown.displayName = 'MarkdownStub';

const mod = {
  MarkdownIt: function MarkdownIt() {
    return { use() { return this; }, render: (s: unknown) => String(s) };
  },
  renderRules: {},
} satisfies StubOf<typeof import('react-native-markdown-display')>;

export default Markdown;
export const { MarkdownIt, renderRules } = mod;
