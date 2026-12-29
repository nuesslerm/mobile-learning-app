import type { ReaderAnswer, ReaderSource } from '../domain/answer';

export function controlledCapture() {
  let receive: ((part: ReaderAnswer) => void) | undefined;
  const source: ReaderSource = {
    prompt: 'Tap + to start a new problem',
    start(publish) {
      receive = publish;
      return () => { receive = undefined; };
    },
  };
  return { source, deliver: (part: ReaderAnswer) => receive?.(part) };
}
