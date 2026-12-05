import { useLifetime } from '@lib/effects';
import { Logger } from '@lib/logging';
import { createContext, useCallback, useContext, useId, useRef, useState, useSyncExternalStore, type ReactNode, type Ref, type RefObject } from 'react';
import { Platform, StyleSheet, UIManager, View } from 'react-native';
import { WebView } from 'react-native-webview';
import { Portal, PortalHost, PortalProvider } from 'react-native-teleport';

type Source = { html: string } | { uri: string };
export type PageProps = {
  source: Source;
  nativeRef: RefObject<WebView | null>;
  backgroundColor: string;
  beforeLoad?: string;
  canvas: boolean;
  onData: (raw: string) => void;
  onLoadStart: () => void;
  onTerminate: () => void;
};
export type Owner = { host: string; props: RefObject<PageProps> };
export type Page = { id: number; native: WebView | null; ready?: string; owner?: Owner };

// An editor opened right after another must not wait for a page that is still loading: two spares are kept warm.
const SPARE_PAGES = 2;

export class EditorPages {
  private nextId = 0;
  private spares: Page[] = Array.from({ length: SPARE_PAGES }, () => this.newPage());
  private pages: Page[] = [...this.spares];
  private listeners = new Set<() => void>();

  constructor(readonly source: Source) {}

  private newPage(): Page {
    return { id: this.nextId++, native: null };
  }

  snapshot = () => this.pages;
  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => { this.listeners.delete(listener); };
  };

  private publish(pages: Page[]) {
    this.pages = pages;
    for (const notify of this.listeners) notify();
  }

  attach(owner: Owner) {
    const [page] = this.spares.splice(Math.max(0, this.spares.findIndex((spare) => spare.ready)), 1);
    const replacement = this.newPage();
    this.spares.push(replacement);
    page.owner = owner;
    owner.props.current.nativeRef.current = page.native;
    this.publish([...this.pages, replacement]);
    Logger.info('editor.page_acquired', { ready: !!page.ready, readySpares: this.spares.filter((spare) => spare.ready).length });
    if (page.ready) owner.props.current.onData(page.ready);
    return () => {
      owner.props.current.nativeRef.current = null;
      page.owner = undefined;
      this.publish(this.pages.filter((other) => other !== page));
    };
  }
}

const Pages = createContext<EditorPages | null>(null);
const parked = 'leetcode-editor-standby';
const fill = { flex: 1 };

function PhysicalPage({ source, bind, onData, onStart, beforeLoad, backgroundColor, canvas, onTerminate }: {
  source: Source; bind: Ref<WebView>; onData: (raw: string) => void;
  onStart: () => void; onTerminate: () => void; beforeLoad?: string; backgroundColor?: string; canvas: boolean;
}) {
  return <WebView<object> testID="CodeEditorInput" ref={bind} source={source}
    preloadOnMount={Platform.OS === 'ios' && canvas}
    injectedJavaScriptBeforeContentLoaded={beforeLoad}
    onMessage={(event) => onData(event.nativeEvent.data)}
    onContentProcessDidTerminate={onTerminate}
    onLoadStart={onStart} onLoadEnd={() => Logger.info('editor.webview.load_end', {})}
    onError={(e) => Logger.warn('editor.webview.error', { desc: e.nativeEvent.description })}
    onHttpError={(e) => Logger.warn('editor.webview.http_error', { statusCode: e.nativeEvent.statusCode })}
    onRenderProcessGone={(e) => Logger.error('editor.webview.process_gone', { didCrash: e.nativeEvent.didCrash })}
    originWhitelist={['*']} javaScriptEnabled domStorageEnabled={false} bounces={false} scrollEnabled={false}
    keyboardDisplayRequiresUserAction={false} hideKeyboardAccessoryView allowsInlineMediaPlayback
    style={{ flex: 1, backgroundColor }} />;
}

function ResidentPage({ page, source }: { page: Page; source: Source }) {
  const shown = useRef(page);
  shown.current = page;
  const bind = useCallback((view: WebView | null) => {
    shown.current.native = view;
    if (shown.current.owner) shown.current.owner.props.current.nativeRef.current = view;
  }, []);
  return <Portal hostName={page.owner?.host ?? parked} style={StyleSheet.absoluteFill}>
    <PhysicalPage source={source} bind={bind} canvas backgroundColor={page.owner?.props.current.backgroundColor}
      onStart={() => {
        page.ready = undefined;
        page.owner?.props.current.onLoadStart();
      }}
      onTerminate={() => {
        page.ready = undefined;
        if (page.owner) page.owner.props.current.onTerminate();
        else page.native?.reload();
      }}
      onData={(raw) => {
        if (page.owner) {
          page.owner.props.current.onData(raw);
          return;
        }
        try {
          if (JSON.parse(raw)?.type === 'ready') page.ready = raw;
        } catch (error) {
          Logger.withError(error).debug('editor.message.parse_skip');
        }
      }} />
  </Portal>;
}

function ResidentPages({ pages }: { pages: EditorPages }) {
  const snapshot = useSyncExternalStore(pages.subscribe, pages.snapshot);
  return <View pointerEvents="none" accessibilityElementsHidden importantForAccessibility="no-hide-descendants" style={[StyleSheet.absoluteFill, { opacity: 0 }]}>
    <PortalHost name={parked} style={StyleSheet.absoluteFill} />
    {snapshot.map((page) => <ResidentPage key={page.id} page={page} source={pages.source} />)}
  </View>;
}

function NativePages({ children, getSource }: { children: ReactNode; getSource: () => Source }) {
  const [pages] = useState(() => new EditorPages(getSource()));
  return <PortalProvider><Pages.Provider value={pages}>
    {children}<ResidentPages pages={pages} />
  </Pages.Provider></PortalProvider>;
}

export function PreparedEditorPages({ children, getSource }: { children: ReactNode; getSource: () => Source }) {
  if (Platform.OS === 'ios' && UIManager.hasViewManagerConfig('PortalHostView')) {
    return <NativePages getSource={getSource}>{children}</NativePages>;
  }
  return <>{children}</>;
}

/** The place a resident page is drawn in: it claims the page while it is on screen and hands it back when it leaves. */
function ResidentHost({ pages, host, props }: { pages: NonNullable<React.ContextType<typeof Pages>>; host: string; props: RefObject<PageProps> }) {
  useLifetime(() => pages.attach({ host, props }));
  return (
    <View collapsable={false} style={fill}>
      <PortalHost name={host} style={fill} />
    </View>
  );
}

export function EditorPage(props: PageProps) {
  const pages = useContext(Pages);
  const host = useId();
  const latest = useRef(props);
  latest.current = props;
  const { source, nativeRef } = props;
  const resident = props.canvas && pages && ('uri' in source && 'uri' in pages.source
    ? source.uri === pages.source.uri : 'html' in source && 'html' in pages.source && source.html === pages.source.html);
  if (resident) return <ResidentHost pages={pages} host={host} props={latest} />;
  return <PhysicalPage {...props} bind={nativeRef} onStart={props.onLoadStart} />;
}
