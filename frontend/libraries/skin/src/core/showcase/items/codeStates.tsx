import type { CodeBlockProps, DiffViewProps, MarkdownProps } from '../../../ports/Surfaces';
import { useSkin } from '../../SkinContext';
import { fill, states } from './basicStates';
import { CODING_AGENT_DIFF } from './codingAgent';

const noop = () => undefined;
const SNIPPET = "const greeting = 'hello';\nconsole.log(greeting);\n";

type Code = Omit<CodeBlockProps, 'code' | 'testID'>;

function CodeBlockState(props: Code) {
  const skin = useSkin();
  return <skin.CodeBlock {...props} code={SNIPPET} />;
}

export const CODE_BLOCK_STATES = fill(
  states<Code>(CodeBlockState, [
    { id: 'plain' },
    { id: 'titled', title: 'snippet.ts', language: 'ts' },
    { id: 'copyable', title: 'snippet.ts', language: 'ts', onCopy: noop },
  ]),
);

function MarkdownState(props: MarkdownProps) {
  const skin = useSkin();
  return <skin.Markdown {...props} />;
}

export const MARKDOWN_STATES = fill(
  states<MarkdownProps>(MarkdownState, [
    { id: 'prose', content: '## Two Sum\n\nKeep a map of **seen** numbers and look up `target - n`.\n\n- One pass\n- Constant work per number\n\n[Read the editorial](https://example.com/two-sum)\n' },
    { id: 'fenced', content: 'Here is a fenced block:\n\n```ts\nconst answer = 42;\nconsole.log(answer);\n```\n' },
    { id: 'copyable', content: 'Here is a fenced block:\n\n```ts\nconst answer = 42;\nconsole.log(answer);\n```\n', onCopyCode: noop },
  ]),
);

type Diff = Pick<DiffViewProps, 'files'>;

function DiffViewState(props: Diff) {
  const skin = useSkin();
  return <skin.DiffView {...props} />;
}

export const DIFF_VIEW_STATES = fill(
  states<Diff>(DiffViewState, [
    { id: 'one-file', files: CODING_AGENT_DIFF.slice(0, 1) },
    { id: 'two-files', files: CODING_AGENT_DIFF },
  ]),
);
