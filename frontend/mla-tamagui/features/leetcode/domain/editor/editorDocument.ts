type EditorDocumentSnapshot<Language extends string> = {
  language: Language;
  text: string;
  webViewText: string;
};

export type DocumentChange = 'page' | 'screen' | 'startup';

type Listener = (change: DocumentChange) => void;

export type EditorDocumentSource<Language extends string> = {
  getSnapshot: () => EditorDocumentSnapshot<Language>;
  subscribe: (listener: Listener) => () => void;
};

export function createEditorDocument<Language extends string>(language: Language, text: string) {
  let snapshot: EditorDocumentSnapshot<Language> = { language, text, webViewText: text };
  const listeners = new Set<Listener>();

  function publish(next: EditorDocumentSnapshot<Language>, change: DocumentChange) {
    if (snapshot.language === next.language && snapshot.text === next.text && snapshot.webViewText === next.webViewText) return;
    snapshot = next;
    for (const listener of listeners) listener(change);
  }

  return {
    getSnapshot: () => snapshot,
    subscribe(listener: Listener) {
      listeners.add(listener);
      return () => { listeners.delete(listener); };
    },
    setDocument(nextLanguage: Language, text: string) {
      publish({ language: nextLanguage, text, webViewText: text }, 'screen');
    },
    setText(text: string, origin: DocumentChange) {
      publish({ ...snapshot, text, webViewText: origin === 'startup' ? snapshot.webViewText : text }, origin);
    },
  };
}
