import { Logger } from '@lib/logging';
import type { SkinTabColors } from '@lib/skin';
import { useCallback, useImperativeHandle, useMemo, useRef, useState, type Ref } from 'react';
import {
  Linking,
  Platform,
  ScrollView,
  View,
  Pressable,
} from 'react-native';
import { editorHtml } from './richEditorDocument';
import { useTabColors } from './TabControls';
import { TabIcon, TabText as Text, TabInput as TextInput } from './tabParts';

const items = [
  ['paragraph', 'Body', 'pilcrow'],
  ['heading1', 'H1', 'heading-1'],
  ['heading2', 'H2', 'heading-2'],
  ['heading3', 'H3', 'heading-3'],
  ['bold', 'Bold', 'bold'],
  ['italic', 'Italic', 'italic'],
  ['strike', 'Strike', 'strikethrough'],
  ['bulletList', 'Bullet list', 'list'],
  ['orderedList', 'Numbered list', 'list-ordered'],
  ['taskList', 'Task list', 'list-todo'],
  ['quote', 'Quote', 'quote'],
  ['inlineCode', 'Inline code', 'code'],
  ['codeBlock', 'Code block', 'file-code'],
  ['link', 'Link', 'link'],
  ['image', 'Image', 'image'],
] as const;

/** The document in the skin's colours: its own follow the device's scheme, which the app's may differ from. */
function inColors(html: string, c: SkinTabColors) {
  return html.replace(
    '</style>',
    `:root{--background:${c.bg};--editor-surface:${c.bg};--foreground:${c.ink};--muted-foreground:${c.muted};--muted:${c.surface};--border:${c.border};--primary:${c.ink};--primary-foreground:${c.bg};--accent-link:${c.focus}}</style>`
  );
}

export type RichNoteEditorHandle = { setEditable: (enabled: boolean) => void };

export function RichNoteEditor({
  ref,
  value,
  editable,
  onChange,
}: {
  ref?: Ref<RichNoteEditorHandle>;
  value: string;
  editable: boolean;
  onChange: (text: string) => void;
}) {
  const c = useTabColors();
  const bridge = useRef<import('react-native-webview').WebView>(null);
  const [ready, setReady] = useState(false);
  const seed = useRef(value);
  const last = useRef<string | undefined>(undefined);
  const [prompt, setPrompt] = useState('');
  const [url, setUrl] = useState('');
  const browser = useRef<HTMLIFrameElement>(null);
  const initialMode = useRef(editable);
  const loaded = useRef(false);
  const receive = useRef((_: string) => {});
  const inject = useCallback((code: string) => {
    if (Platform.OS === 'web')
      browser.current?.contentWindow?.postMessage({ editorCommand: code }, '*');
    else bridge.current?.injectJavaScript(code + ';true');
  }, []);
  useImperativeHandle(ref, () => ({
    setEditable(enabled) {
      initialMode.current = enabled;
      if (loaded.current) inject('window.note.setEditable(' + JSON.stringify(enabled) + ')');
    },
  }), [inject]);

  receive.current = (raw) => {
    let m;
    try {
      m = JSON.parse(raw);
    } catch (error) {
      Logger.withError(error).debug('coding_agent.note_message_parse_failed');
      return;
    }
    if (m.type === 'ready') {
      loaded.current = true;
      // A change of scheme loads the document anew: what was typed by then goes back in.
      last.current ??= seed.current;
      inject('window.note.setMarkdown(' + JSON.stringify(last.current) + ',0);window.note.setEditable(' + JSON.stringify(initialMode.current) + ')');
      setReady(true);
    }
    if (m.type === 'change' && m.markdown !== last.current) {
      last.current = m.markdown;
      onChange(m.markdown);
    }
    if (
      m.type === 'openLink' &&
      typeof m.url === 'string' &&
      /^https?:\/\//i.test(m.url)
    ) {
      void Linking.openURL(m.url).catch((cause) =>
        Logger.withError(cause).warn('coding_agent.note_link_failed')
      );
    }
    if (m.type === 'prompt') {
      setUrl('');
      setPrompt(m.kind);
    }
  };
  const unbindBrowser = useRef<(() => void) | null>(null);
  const bindBrowser = useCallback((node: HTMLIFrameElement | null) => {
    unbindBrowser.current?.();
    unbindBrowser.current = null;
    browser.current = node;
    if (!node) return;
    const message = (event: MessageEvent) => {
      if (event.source === node.contentWindow && typeof event.data?.editorMessage === 'string') {
        receive.current(event.data.editorMessage);
      }
    };
    window.addEventListener('message', message);
    unbindBrowser.current = () => window.removeEventListener('message', message);
  }, []);
  const WebView =
    Platform.OS === 'web' ? null : require('react-native-webview').WebView;
  const document = inColors(WebView ? editorHtml : webDocument, c);
  const surface = useMemo(
    () =>
      WebView ? (
        <WebView
          ref={bridge}
          source={{ html: document }}
          originWhitelist={['about:blank']}
          keyboardDisplayRequiresUserAction={false}
          hideKeyboardAccessoryView
          onMessage={(e: { nativeEvent: { data: string } }) =>
            receive.current(e.nativeEvent.data)
          }
          style={{ flex: 1, backgroundColor: c.bg }}
        />
      ) : (
        <iframe
          ref={bindBrowser}
          title="Markdown note"
          sandbox="allow-scripts"
          style={{ border: 0, flex: 1, width: '100%' }}
          srcDoc={document}
        />
      ),
    [WebView, bindBrowser, document, c.bg]
  );
  const finish = (answer: string | null) => {
    inject('window.noteUrl(' + JSON.stringify(answer) + ')');
    setPrompt('');
  };
  return (
    <View style={{ flex: 1, backgroundColor: c.bg }}>
      <View style={{ height: 42, borderBottomWidth: 1, borderColor: c.border }}>
        <ScrollView
          horizontal
          keyboardShouldPersistTaps="always"
          showsHorizontalScrollIndicator={false}
          contentContainerStyle={{
            alignItems: 'center',
            paddingHorizontal: 8,
            gap: 6,
          }}
        >
          {items.map(([cmd, label, icon]) => (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={label}
              disabled={!ready || !editable}
              key={cmd}
              style={{
                width: 30,
                height: 30,
                alignItems: 'center',
                justifyContent: 'center',
              }}
              onPress={() =>
                inject('window.note.runCommand(' + JSON.stringify(cmd) + ')')
              }
            >
              <TabIcon name={icon} size={16} color={c.ink} />
            </Pressable>
          ))}
        </ScrollView>
      </View>
      {surface}
      {prompt !== '' && (
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            padding: 8,
            gap: 8,
          }}
        >
          <TextInput
            accessibilityLabel={prompt + ' URL'}
            value={url}
            onChangeText={setUrl}
            placeholder="https://"
            autoFocus
            autoCapitalize="none"
            style={{ flex: 1, color: c.ink }}
          />
          <Text onPress={() => finish(null)} style={{ color: c.ink }}>
            Cancel
          </Text>
          <Text onPress={() => finish(url)} style={{ color: c.ink }}>
            Insert
          </Text>
        </View>
      )}
    </View>
  );
}
const webDocument = editorHtml.replace(
  '<script>',
  `<script>window.ReactNativeWebView={postMessage:editorMessage=>parent.postMessage({editorMessage},'*')};window.addEventListener('message',e=>{if(e.source!==parent||typeof e.data?.editorCommand!=='string')return;const s=document.createElement('script');s.textContent=e.data.editorCommand;document.body.appendChild(s);s.remove()});</script><script>`
);
