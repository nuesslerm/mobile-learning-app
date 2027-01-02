import { useState } from 'react';

import type { DiffFile } from '../../../ports/Surfaces';
import { useSkin } from '../../SkinContext';
import { ShowcaseCompare } from '../showcaseEnv';

export const CODING_AGENT_DIFF: DiffFile[] = [
  {
    path: 'src/index.ts',
    additions: 2,
    deletions: 1,
    hunks: [
      {
        header: '@@ -1,3 +1,4 @@',
        lines: [
          {
            kind: 'ctx',
            text: 'export function greet() {',
            oldNo: 1,
            newNo: 1,
          },
          { kind: 'del', text: '  return "hi";', oldNo: 2 },
          { kind: 'add', text: '  const name = "world";', newNo: 2 },
          { kind: 'add', text: '  return `hello, ${name}`;', newNo: 3 },
          { kind: 'ctx', text: '}', oldNo: 3, newNo: 4 },
        ],
      },
    ],
  },
  {
    path: 'README.md',
    additions: 1,
    deletions: 0,
    hunks: [
      {
        header: '@@ -10,1 +10,2 @@',
        lines: [
          { kind: 'ctx', text: '## Usage', oldNo: 10, newNo: 10 },
          { kind: 'add', text: 'Run `npm install` before use.', newNo: 11 },
        ],
      },
    ],
  },
];

export function CodeBlockItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="code-block"
      testID="ShowcaseCodeBlock"
      preview={
        <skin.CodeBlock
          code={"const greeting = 'hello';\nconsole.log(greeting);\n"}
          language="ts"
          title="snippet.ts"
          testID="Showcase-CodingAgent-CodeBlock"
        />
      }
    />
  );
}

export function MarkdownItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="markdown"
      testID="ShowcaseMarkdown"
      preview={
        <skin.Stack testID="Showcase-CodingAgent-Markdown">
          <skin.Markdown
            content={
              'Here is a fenced block:\n\n```ts\nconst answer = 42;\nconsole.log(answer);\n```\n'
            }
          />
        </skin.Stack>
      }
    />
  );
}

export function DiffViewItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="diff-view"
      testID="ShowcaseDiffView"
      preview={
        <skin.DiffView
          files={CODING_AGENT_DIFF}
          testID="Showcase-CodingAgent-DiffView"
        />
      }
    />
  );
}

export function ComposerItem() {
  const skin = useSkin();
  const [text, setText] = useState('');
  const [isRunning, setIsRunning] = useState(false);
  return (
    <ShowcaseCompare
      itemId="composer"
      testID="ShowcaseComposer"
      preview={
        <skin.Stack gap="sm" testID="Showcase-CodingAgent-Composer">
          <skin.Composer
            value={text}
            onChangeText={setText}
            onSend={() => setText('')}
            sendLabel="Send"
            canSend={text.trim().length > 0}
            sending={isRunning}
            placeholder="Compose a coding-agent turn…"
          />
          <skin.Button
            emphasis="outline"
            label={isRunning ? 'Stop running' : 'Start running'}
            testID="Showcase-CodingAgent-ToggleRunning"
            onPress={() => setIsRunning((running) => !running)}
          />
        </skin.Stack>
      }
    />
  );
}
