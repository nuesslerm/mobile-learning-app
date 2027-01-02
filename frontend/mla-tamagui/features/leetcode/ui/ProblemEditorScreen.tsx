import { useOnUnmount } from '@lib/effects';
import { useSkinTheme } from '@lib/skin';
import { useKeyboardFrame } from '@lib/keyboard';
import { useNativeHeaderStore } from '@lib/navigation';
import { Row, Stack } from '@lib/skin/layout';
import { IconButton, KeyboardToolbarScroll, KeyboardToolbarTarget, MenuScreenHeader, Spinner, useNativeHeaderHeight } from '@lib/skin/ui';
import { backOrReplace, useRouteNavigation } from './useRouteAction';
// The problem editor screen: the code editor, its keyboard rails and the console (action bar, dock, Testcase and Run Result sheet).
import { Logger } from '@lib/logging';
import { toast } from 'sonner-native';

import { useUnsavedChangesRequestStore } from '../state/unsavedChangesRequestStore';
import type { EditAlternative } from '../domain/voice/commands';
import { router, useFocusEffect } from 'expo-router';
import React from 'react';
import { BackHandler, Platform, Pressable, View, type LayoutChangeEvent, type ScrollViewInstance } from 'react-native';

import { useLeetCode } from '../state/useCases';
import { useLeetCodeFlag } from '../state/useLeetCodeFlag';
import {
  EditorInput,
  type EditorInputHandle,
} from './editor/EditorInput';
import type { EditOutcome, EditTarget } from '../domain/editor/voiceEditPlan';
import { useErrorJump } from '../state/run/useErrorJump';
import type { PlanEditor } from '../plan';
import { toEditorLanguage } from '../domain/editor/languageProfile';
import { lineHeightFor } from '../domain/editor-settings/editorPreferences';
import { createEditorDocument, type DocumentChange } from '../domain/editor/editorDocument';
import { type Selection } from '../domain/editor/types';
import type { Blind75Problem } from '../domain/models';
import type { PageGeometry } from '../domain/ports';
import { CANVAS_FONT_SCALE, CANVAS_GUTTER_WIDTH, CANVAS_LINE_HEIGHT_SCALE, CANVAS_LINE_INSET } from '../domain/editor/canvasMetrics';
import type { BlocksSource } from './blocks/BlockView';
import { EditorHelperRails } from './editor/helperbars/EditorHelperRails';
import { useVoiceApply } from '../state/useVoiceApply';
import { useVoiceEdit } from '../state/useVoiceEdit';
import { useLeetCodeAuthStore } from '../state/authStore';
import { useCodeHistoryRequestStore } from '../state/codeHistoryRequestStore';
import { useCodeHistoryStore } from '../state/codeHistoryStore';
import { useResetCodeRequestStore } from '../state/resetCodeRequestStore';

import { DiffToggle } from './DiffToggle';
import { VoiceEditLayer } from './VoiceEditLayer';
import { useVoiceActions, type VoiceActions } from './useVoiceActions';
import { iosCanvas, nativeCanvas } from './editor/canvasPlatform';
import { StartupOverlay } from './editor/StartupOverlay';
import { useCanvasLook } from './editor/useCanvasLook';
import { useStartupInput } from './editor/useStartupInput';
import { EDITOR_LANGUAGES, editorLanguageMenu, type EditorLanguage } from './editor-header/editorLanguageMenu';
import { editorHeaderSpec } from './editor-header/editorHeaderSpec';
import { editorSettingsMenu } from './editor-settings/editorSettingsMenu';
import { SymbolBarSheet } from './editor-settings/SymbolBarSheet';
import { useSymbolBarSheet } from './editor-settings/useSymbolBarSheet';
import { railStyleMenu } from './editor-settings/railStyleMenu';
import { useSymbolBarStore } from '../state/editor/symbolBarStore';
import { useCodeDrafts, type CodeDraftSession, type DraftStatus } from '../state/editor/useCodeDrafts';
import { useEditorPreferencesStore } from '../state/editor/editorPreferencesStore';
import { useConsole } from '../state/console/useConsole';
import { EDITOR_ZONE_MIN_HEIGHT } from '../domain/console/layout';
import { useConsoleFocus } from './console/useConsoleFocus';
import { ConsoleActionBar } from './console/ConsoleActionBar';
import { ConsoleDock } from './console/ConsoleDock';
import { ConsoleFooter } from './console/ConsoleFooter';
import { ConsoleSheet } from './console/ConsoleSheet';
import { PendingOverlay } from './console/PendingOverlay';
import { RunResult } from './console/RunResult';

function pickStarterCode(
  starterCode: Record<string, string> | undefined,
  lang: EditorLanguage
): string {
  if (!starterCode) return '';
  return starterCode[lang] ?? Object.values(starterCode)[0] ?? '';
}

const MAX_EDITOR_HEADER_UNDERLAP = 12;

const EDITOR_LOOK = nativeCanvas ? 'canvas' : 'panel';
const EDITOR_ZONE = { flex: 1, minHeight: EDITOR_ZONE_MIN_HEIGHT, paddingHorizontal: nativeCanvas ? 0 : 13, paddingVertical: nativeCanvas ? 0 : 7 };
// the row held the language picker off iOS, where it is empty and was 7 points tall: the baselines have it so
const DIFF_ROW = { minHeight: nativeCanvas ? 7 : 30 };

const engineLanguage = (lang: EditorLanguage) => toEditorLanguage(lang) ?? 'python';

const saveStatusOf = (draft: DraftStatus | undefined, isDirty: boolean): DraftStatus => draft ?? (isDirty ? 'unsaved' : 'saved');

function headingOf(problem: Blind75Problem | undefined) {
  if (!problem) return { title: 'Problem', subtitle: undefined };
  const { title, category, difficulty } = problem;
  return { title, subtitle: `${category} · ${difficulty[0]?.toUpperCase()}${difficulty.slice(1)}` };
}

/** Undo is a header button of the canvas editor only; the web page has the keyboard for it. */
function useUndo(editorRef: React.RefObject<EditorInputHandle | null>) {
  const [available, setAvailable] = React.useState(false);
  const forget = React.useCallback(() => setAvailable(false), []);
  return {
    forget,
    report: nativeCanvas ? setAvailable : undefined,
    undo: nativeCanvas && available ? () => editorRef.current?.undo() : undefined,
  };
}

/** What moves when the editor page replaces the startup overlay: the text's left edge, its first line, the line height and how far the text wraps. */
function swapShift(page: PageGeometry, overlayHeight: number, overlay: { fontSize: number; lineHeight: number }) {
  return {
    textLeftDx: page.textLeft - (CANVAS_GUTTER_WIDTH + CANVAS_LINE_INSET),
    firstLineTopDy: page.firstLineTop,
    lineHeightDy: page.lineHeight - overlay.lineHeight,
    contentHeightDy: page.contentHeight - overlayHeight,
    overlayLines: Math.round(overlayHeight / overlay.lineHeight),
    pageLines: Math.round(page.contentHeight / page.lineHeight),
    pageFont: `${page.fontFamily} ${page.fontSize}`,
    overlayFont: `Menlo ${overlay.fontSize}`,
    gutterDx: page.gutterWidth - CANVAS_GUTTER_WIDTH,
  };
}

const subscribeNever = () => () => undefined;
// False while the web export's prerendered page hydrates (it has no problem yet), true from the next render on and always on a phone.
const useHydrated = () => React.useSyncExternalStore(subscribeNever, () => true, () => false);

/** Off by default, the code stays wired: see domain/featureFlags.ts. */
function EditButtons({ problemId, actions, dismissKeyboard }: { problemId: string | undefined; actions: VoiceActions; dismissKeyboard: () => void }) {
  return (
    <Row gap="sm">
      <IconButton
        testID="ProblemEditorTextEditStartButton"
        icon="pencil"
        variant="primary"
        accessibilityLabel="Type an edit instruction"
        onPress={() => {
          Logger.info('editor_v2.text_edit_button.tap', { problemId });
          dismissKeyboard();
          actions.startText();
        }}
      />
      <IconButton
        testID="ProblemEditorVoiceStartButton"
        icon="mic"
        variant="primary"
        accessibilityLabel="Start voice edit"
        onPress={() => {
          Logger.info('editor_v2.voice_start_button.tap', { problemId });
          dismissKeyboard();
          void actions.start();
        }}
      />
    </Row>
  );
}

/** The iOS navigation bar: where it ends when the editor runs under it, or that the editor starts below it. */
function useNativeHeader(underlap: boolean | undefined) {
  const shown = useNativeHeaderStore((state) => state.enabled) && iosCanvas;
  const height = useNativeHeaderHeight();
  const bottom = shown && underlap && height ? height : undefined;
  return { bottom, aboveEditor: shown && bottom === undefined };
}

export type WorkspaceEditorHandle = PlanEditor & { leaveCodeTab: () => void; restore: (code: string, language: string) => void };

/** The tab bar under the header and what the other tabs show in the editor's place. */
export type EditorTabs = { bar: React.ReactNode; panels: React.ReactNode; codeShown: boolean };

// The editor stays mounted behind the other tabs: on the web it is not displayed, natively it is kept laid out and unseen.
const COVERED = Platform.OS === 'web'
  ? ({ display: 'none' } as const)
  : ({ position: 'absolute', width: '100%', height: '100%', opacity: 0, pointerEvents: 'none' } as const);

type EditorScreenProps = {
  id?: string;
  seed?: string;
  lang?: EditorLanguage;
  workspaceRef?: React.Ref<WorkspaceEditorHandle>;
  underlapNativeHeader?: boolean;
  onConsoleOpenChange?: (open: boolean) => void;
  onBlocksSource?: (source: BlocksSource) => void;
  tabs?: EditorTabs;
};

/** The editor under its tab bar: covered, not unmounted, while another tab shows. */
function TabbedBody({ tabs, headerBottom, children }: { tabs: EditorTabs | undefined; headerBottom: number | undefined; children: React.ReactNode }) {
  if (!tabs) return children;
  const covered = !tabs.codeShown;
  return (
    <>
      <View style={{ paddingTop: headerBottom }}>{tabs.bar}</View>
      <View style={covered ? COVERED : { flex: 1 }}
        {...(covered && Platform.OS !== 'web' ? ({ accessibilityElementsHidden: true, importantForAccessibility: 'no-hide-descendants' } as const) : {})}>
        {children}
      </View>
      {tabs.panels}
    </>
  );
}

// With tabs, the bar already sits below the glass header, so the code needs no inset of its own.
function scrollInset(tabs: EditorTabs | undefined, headerBottom: number | undefined, underlap: number) {
  if (tabs || headerBottom === undefined) return {};
  return { contentInsetAdjustmentBehavior: 'never' as const, contentContainerStyle: { paddingTop: Math.max(0, headerBottom - underlap) } };
}

export function ProblemEditorScreen(props: EditorScreenProps) {
  const draftProblemId = Platform.OS !== 'web' && props.seed === undefined ? props.id : undefined;
  const { session, loading } = useCodeDrafts(draftProblemId, EDITOR_LANGUAGES);
  if (loading) {
    return <Stack fill align="center" distribute="center" surface="base"><Spinner /></Stack>;
  }
  return <ProblemEditorContent {...props} drafts={session} />;
}

function ProblemEditorContent({
  id,
  seed,
  lang: initialLang,
  workspaceRef,
  underlapNativeHeader,
  onConsoleOpenChange,
  onBlocksSource,
  tabs,
  drafts,
}: EditorScreenProps & { drafts?: CodeDraftSession }) {
  const { colors } = useSkinTheme();
  const { leave, pushRoute } = useRouteNavigation();
  const { run, libraryContent } = useLeetCode();
  const problem = React.useMemo(() => id ? libraryContent.problem(id) : undefined, [id, libraryContent]);
  const problemId = problem?.id;
  const starterCode = problem?.starterCode;

  const [document] = React.useState(() => {
    const language = initialLang ?? 'python3';
    return createEditorDocument(language, drafts?.read(language) ?? (seed || pickStarterCode(starterCode, language)));
  });
  const { language: lang, text: editorText } = React.useSyncExternalStore(document.subscribe, document.getSnapshot, document.getSnapshot);
  const editorLanguage = engineLanguage(lang);
  const [editorReady, setEditorReady] = React.useState(false);
  useFocusEffect(React.useCallback(() => {
    if (!editorReady) return;
    // A hidden WebView starting freezes a slow Android UI thread, so it waits until the editor has settled.
    const timer = setTimeout(() => run({ kind: 'WarmUpRunner', lang }), 1500);
    return () => clearTimeout(timer);
  }, [editorReady, lang, run]));
  const [editorSelection, setEditorSelection] = React.useState<Selection>({
    start: 0,
    end: 0,
  });

  const startup = useStartupInput();
  const editorRef = React.useRef<EditorInputHandle>(null);
  const { forget: forgetUndo, report: reportUndo, undo } = useUndo(editorRef);
  const publishBlocksSource = React.useCallback((next: EditorLanguage, ready: boolean) => {
    onBlocksSource?.({
      editor: ready ? editorRef.current?.api() ?? null : null,
      language: engineLanguage(next),
      ready,
    });
  }, [onBlocksSource]);
  const { input: startupInput, focused: startupFocused, height: overlayHeight, track: trackStartupOverlay, abandon: abandonStartupInput } = startup;
  const handleHydrated = React.useCallback((ready: boolean) => {
    setEditorReady(ready);
    trackStartupOverlay(ready, startupFocused);
    publishBlocksSource(lang, ready);
  }, [lang, publishBlocksSource, startupFocused, trackStartupOverlay]);
  // The editor's focus lives in a WebView that React Native does not track, so Keyboard.dismiss() and the scroll view's
  // tap-away reach nothing; the editor is told to blur itself.
  const dismissEditorKeyboard = React.useCallback(() => {
    Logger.debug('editor_v2.keyboard_dismiss', { problemId });
    startupInput.current?.blur();
    editorRef.current?.blur();
  }, [problemId]);
  const aiEdit = useLeetCodeFlag('aiEdit');
  const scrollRef = React.useRef<ScrollViewInstance>(null);
  const errorJump = useErrorJump(editorRef);
  const scrollToEditor = React.useCallback((line: number) => {
    Logger.info('editor_v2.run_error.scroll_to_editor', { line });
    scrollRef.current?.scrollTo({ y: 0, animated: true });
  }, []);
  const backSubscription = React.useRef<ReturnType<typeof BackHandler.addEventListener> | null>(null);
  function handleConsoleVisibilityChange(open: boolean) {
    onConsoleOpenChange?.(open);
    backSubscription.current?.remove();
    backSubscription.current = open && Platform.OS === 'android'
      ? BackHandler.addEventListener('hardwareBackPress', handleHardwareBack)
      : null;
  }

  const consoleRuntime = {
    editor: () => !startupFocused ? editorRef.current : null,
    latest: () => ({ text: editorText, lang }),
    dismissKeyboard: dismissEditorKeyboard,
    errorJump,
    onRevealed: scrollToEditor,
    onOpenChange: handleConsoleVisibilityChange,
    onStale: () => toast('Code changed while it ran', { description: 'Run it again to see its result.' }),
  };
  const consoleState = useConsole(problem, consoleRuntime);
  const { closeConsole, openConsole, resetCases, clearResult: clearConsoleResult, onCodeChanged: onConsoleCodeChanged, pending: consolePending } = consoleState;
  const { setEditorAttached, handleHardwareBack } = consoleState;
  useOnUnmount(() => {
    setEditorAttached(false);
    backSubscription.current?.remove();
    backSubscription.current = null;
  });
  const consoleOpen = consoleState.open;
  const keyboard = useKeyboardFrame();
  const { bottom: nativeHeaderBottom, aboveEditor: headerAboveEditor } = useNativeHeader(underlapNativeHeader);
  const [rootHeight, setRootHeight] = React.useState(0);
  const startupOverlayShown = iosCanvas && (!editorReady || startupFocused);
  const consoleFocus = useConsoleFocus({ editorRef, keyboardVisible: keyboard.visible, dismissEditorKeyboard, openConsole, closeConsole });
  const handleResetCases = React.useCallback(() => {
    resetCases();
    toast('Testcases reset');
  }, [resetCases]);
  const hydrated = useHydrated();
  const { run: runConsole } = consoleState;
  const consoleActions = {
    onOpen: consoleFocus.open,
    onReset: handleResetCases,
    onRun: () => void runConsole('run'),
    onSubmit: () => void runConsole('submit'),
    pending: consolePending !== null,
    ...(hydrated ? { noCases: !consoleState.hasBundled, noSelectedCase: !consoleState.selected } : { noCases: false, noSelectedCase: false }),
  };
  const [diffMode, setDiffMode] = React.useState(false);
  // whether a voice or plan edit has left a mark: the editor holds the mark and the range, the screen only the toggle
  const [hasEdit, setHasEdit] = React.useState(false);
  const isLoggedIn = useLeetCodeAuthStore((s) => s.isLoggedIn);
  const username = useLeetCodeAuthStore((s) => s.username);
  const clearCredentials = useLeetCodeAuthStore((s) => s.clearCredentials);
  const recordSnapshot = useCodeHistoryStore((s) => s.record);
  const historyCount = useCodeHistoryStore(
    (s) => s.snapshots.filter((snap) => snap.problemId === problemId).length
  );

  // Snapshot the buffer that is ABOUT to be replaced, not the replacement --
  // history is only worth anything if it holds what you are losing.
  type SnapshotReason = Parameters<typeof recordSnapshot>[0]['reason'];
  const snapshotCode = React.useCallback(
    (reason: SnapshotReason, code: string) => {
      if (!problem) return;
      recordSnapshot({
        problemId: problem.id,
        language: lang,
        code,
        reason,
      });
    },
    [problem, lang, recordSnapshot]
  );
  const snapshot = React.useCallback((reason: SnapshotReason, code = editorText) => snapshotCode(reason, code), [editorText, snapshotCode]);

  // The editor as a voice edit sees it: read for the plan and applied at the revision the plan was made for.
  const editorTarget = React.useMemo<EditTarget>(
    () => ({
      basis: () => editorRef.current?.basis() ?? Promise.resolve(null),
      applyEdit: (edit) => editorRef.current?.applyEdit(edit) ?? Promise.resolve({ ok: false, reason: 'not-ready', code: 'not-ready' }),
    }),
    []
  );
  const voiceEdit = useVoiceEdit(editorText, lang, `${id ?? 'problem'}.m4a`, {
    problemId: problemId ?? null,
    readBasis: editorTarget.basis,
  });

  const isDirty = editorText !== pickStarterCode(starterCode, lang);
  const saveDraft = drafts?.save;
  const readDraft = drafts?.read;
  const draftStatus = drafts?.status(lang);
  const updateCode = React.useCallback((
    code: string,
    language: EditorLanguage = lang,
    origin: DocumentChange = 'screen',
  ) => {
    if (language === document.getSnapshot().language) document.setText(code, origin);
    else document.setDocument(language, code);
    saveDraft?.(language, code === pickStarterCode(starterCode, language) ? null : code);
  }, [document, lang, starterCode, saveDraft]);
  const requestUnsavedChanges = useUnsavedChangesRequestStore((s) => s.request);

  // Only a language the problem has a starter for: without one the buffer would be another language's code under this one's name
  const availableLanguages = React.useMemo(
    () => EDITOR_LANGUAGES.filter((candidate) => starterCode?.[candidate] !== undefined),
    [starterCode]
  );

  const handleLanguageChange = React.useCallback(
    (nextLang: EditorLanguage) => {
      if (!availableLanguages.includes(nextLang)) {
        Logger.warn('editor_v2.language_change.refused', { to: nextLang, problemId });
        return;
      }
      Logger.info('editor_v2.language_change', {
        from: lang,
        to: nextLang,
        problemId,
      });
      abandonStartupInput(editorReady);
      snapshot('language-switch');
      forgetUndo();
      document.setDocument(nextLang, readDraft?.(nextLang) ?? pickStarterCode(starterCode, nextLang));
      publishBlocksSource(nextLang, editorReady);
      clearConsoleResult();
      run({ kind: 'WarmUpRunner', lang: nextLang });
    },
    [availableLanguages, lang, problemId, starterCode, snapshot, clearConsoleResult, run, readDraft, editorReady, publishBlocksSource, document, abandonStartupInput, forgetUndo]
  );

  const handleFormat = React.useCallback(async () => {
    try {
      const formatted = await run({ kind: 'FormatCode', lang, code: editorText });
      snapshot('format');
      updateCode(formatted);
      Logger.info('editor_v2.format.result', {
        length: formatted.length,
        problemId,
      });
      toast.success('Formatted', {
        description: `${formatted.split('\n').length} lines · saved to history`,
      });
    } catch (err) {
      Logger.withError(err)
        .withMetadata({ problemId })
        .error('editor_v2.format.error');
      toast.error('Format failed', {
        description:
          err instanceof Error ? err.message : 'The formatter did not respond.',
      });
    }
  }, [editorText, run, problem, lang, snapshot, updateCode]);

  const updateTypedCode = React.useCallback((next: string, origin: DocumentChange) => {
    updateCode(next, document.getSnapshot().language, origin);
    onConsoleCodeChanged(next);
  }, [document, onConsoleCodeChanged, updateCode]);

  // React follows the page's contentChanged for the text, and the editor marks what the edit changed as it applies it; the screen only shows the toggle.
  const showEdit = React.useCallback((outcome: EditOutcome) => {
    if (!outcome.ok || !outcome.landed) return;
    setHasEdit(true);
    setDiffMode(true);
  }, []);
  const { apply: applyVoice, applyAutomatic, applyAt } = useVoiceApply({ target: editorTarget, voiceEdit, snapshot: snapshotCode, problemId });
  const handleVoiceApply = React.useCallback(
    (alt: EditAlternative) => {
      void applyVoice(alt).then(showEdit);
    },
    [applyVoice, showEdit]
  );

  const sendVoice = React.useCallback(async () => {
    const planned = await voiceEdit.confirmSend();
    if (planned && editorRef.current) showEdit(await applyAutomatic(planned));
  }, [applyAutomatic, showEdit, voiceEdit]);

  const restore = React.useCallback((code: string, language: string) => {
    snapshot('reset');
    editorRef.current?.setTextAndSelection(code, { start: code.length, end: code.length });
    updateCode(code, language as EditorLanguage);
    if (language !== lang) publishBlocksSource(language as EditorLanguage, editorReady);
  }, [editorReady, lang, publishBlocksSource, snapshot, updateCode]);

  React.useImperativeHandle(workspaceRef, () => ({
    language: lang,
    basis: editorTarget.basis,
    applyEdit: async (alt, basis) => {
      const outcome = await applyAt(alt, basis, 'plan-edit');
      showEdit(outcome);
      return outcome;
    },
    leaveCodeTab: () => closeConsole('plan-tab'),
    restore,
  }), [lang, editorTarget, applyAt, showEdit, closeConsole, restore]);

  const handleDiffToggle = React.useCallback(
    (enabled: boolean) => {
      Logger.info('editor_v2.diff_toggle', { enabled, problemId });
      setDiffMode(enabled);
      editorRef.current?.setEditMarkHidden(!enabled);
    },
    [problemId]
  );

  const voiceActions = useVoiceActions({ voiceEdit, problemId, closeConsole, send: sendVoice });

  const handleResetCode = React.useCallback(() => {
    if (!problem) return;
    Logger.info('editor_v2.reset_code.request', { problemId: problem.id });
    leave(() => {
      useResetCodeRequestStore.getState().request({
        problemId: problem.id,
        onConfirm: () => {
          Logger.info('editor_v2.reset_code.confirm', {
            problemId: problem.id,
          });
          // Reset is the most destructive path in the screen and used to be
          // genuinely irreversible -- the dialog said so. Snapshot first.
          snapshot('reset');
          updateCode(pickStarterCode(problem.starterCode, lang));
          clearConsoleResult();
          // The edit mark belongs to the code that was just discarded.
          setHasEdit(false);
          setDiffMode(false);
          editorRef.current?.clearEditMark();
        },
        onCancel: () => {
          Logger.info('editor_v2.reset_code.cancel', { problemId: problem.id });
        },
      });
      router.push(`/leetcode/${problem.id}/reset-code`);
    });
  }, [problem, lang, snapshot, clearConsoleResult, updateCode, leave]);

  const fontSize = useEditorPreferencesStore((s) => s.fontSize);
  // The startup overlay is drawn with the page's own canvas metrics, so the page replaces it without moving the text.
  const overlayMetrics = React.useMemo(() => ({ fontSize: fontSize * CANVAS_FONT_SCALE, lineHeight: lineHeightFor(fontSize) * CANVAS_LINE_HEIGHT_SCALE }), [fontSize]);
  const logSwapShift = React.useCallback((page: PageGeometry) => {
    if (iosCanvas && overlayHeight.current !== 0) Logger.info('editor.swap.shift', swapShift(page, overlayHeight.current, overlayMetrics));
  }, [overlayHeight, overlayMetrics]);
  const tabSize = useEditorPreferencesStore((s) => s.tabSize);
  const wrap = useEditorPreferencesStore((s) => s.wrap);
  const whitespace = useEditorPreferencesStore((s) => s.whitespace);
  const setFontSize = useEditorPreferencesStore((s) => s.setFontSize);
  const setTabSize = useEditorPreferencesStore((s) => s.setTabSize);
  const setWrap = useEditorPreferencesStore((s) => s.setWrap);
  const setWhitespace = useEditorPreferencesStore((s) => s.setWhitespace);
  const railStyle = useSymbolBarStore((state) => state.railStyle);
  const setRailStyle = useSymbolBarStore((state) => state.setRailStyle);
  const symbolBar = useSymbolBarSheet({ editorRef, editorFocused: consoleFocus.editorFocused, dismissEditorKeyboard, problemId });

  const handleBack = () => {
    Logger.info('editor.back', {
      problemId,
      dirty: isDirty,
    });
    const fallback = id ? `/leetcode/${id}/problem` as const : '/';
    if (!isDirty || draftStatus === 'saved') {
      leave(() => backOrReplace(fallback));
      return;
    }
    leave(() => {
      const hasPreviousScreen = router.canGoBack();
      requestUnsavedChanges({
        problemId: problemId ?? '',
        onDiscard: () => {
          snapshot('navigate-away');
          if (hasPreviousScreen) router.back();
          else router.replace(fallback);
        },
        onCancel: () => {},
      });
      router.push(`/leetcode/${id ?? ''}/unsaved`);
    });
  };

  const handleInfo = () => {
    Logger.info('editor_v2.info_tap', { problemId });
    dismissEditorKeyboard();
    if (problem) pushRoute(`/leetcode/${problem.id}/description`);
  };

  const handleHistory = () => {
    Logger.info('editor_v2.history_tap', { problemId, count: historyCount });
    dismissEditorKeyboard();
    if (!problem) return;
    // Register the restore target BEFORE pushing: the sheet
    // is its own route, so it shares no React tree with this
    // screen and needs a restore target.
    leave(() => {
      useCodeHistoryRequestStore.getState().request({
        problemId: problem.id,
        onRestore: restore,
      });
      router.push(`/leetcode/${problem.id}/history`);
    });
  };

  const handleLogin = () => {
    if (isLoggedIn) {
      Logger.info('editor_v2.logout_tap', { problemId });
      clearCredentials();
      return;
    }
    Logger.info('editor_v2.login_tap', { problemId });
    pushRoute('/leetcode/login');
  };

  const { appearance, appScheme, canvasBackground, darkCanvas, darkBackground } = useCanvasLook();
  // Keep the middle of the first editable line below the native bar's touch region.
  const underlap = Math.min(MAX_EDITOR_HEADER_UNDERLAP, Math.floor((lineHeightFor(fontSize) - 1) / 2));
  const headerSpec = editorHeaderSpec({
    ...headingOf(problem),
    historyCount,
    isLoggedIn,
    username,
    busy: consolePending !== null,
    workspace: {
      saveStatus: saveStatusOf(draftStatus, isDirty),
      backgroundColor: canvasBackground,
      railStyle: railStyleMenu(railStyle, setRailStyle),
      language: editorLanguageMenu(lang, availableLanguages, handleLanguageChange, (label) => {
        toast(`${label} is unavailable in this editor`);
      }),
    },
    settings: editorSettingsMenu(
          { fontSize, tabSize, wrap, whitespace },
          {
            onFontSize: setFontSize,
            onTabSize: setTabSize,
            onWrap: setWrap,
            onWhitespace: setWhitespace,
            onSymbolBar: symbolBar.show,
            onFormat: () => {
              Logger.info('editor_v2.format.tap', { problemId, from: 'settings_menu' });
              void handleFormat();
            },
          }
        ),
    onBack: handleBack,
    onInfo: handleInfo,
    onUndo: undo,
    onHistory: handleHistory,
    onLogin: handleLogin,
    onResetCode: handleResetCode,
  });

  return (
    <View testID="ProblemEditorScreen" onLayout={(event: LayoutChangeEvent) => setRootHeight(Math.round(event.nativeEvent.layout.height))} style={[{ flex: 1, backgroundColor: colors.bgBase }, { backgroundColor: canvasBackground }]}>
      <MenuScreenHeader {...headerSpec} glass transparent={nativeHeaderBottom !== undefined} placement="navigator" />
      <TabbedBody tabs={tabs} headerBottom={nativeHeaderBottom}>
      <KeyboardToolbarTarget
        keyboard={keyboard}
        testID="ProblemEditorToolbarTarget"
        toolbarTestID="EditorHelperRails"
        toolbar={() => (
          <EditorHelperRails
            editorRef={editorRef}
            source={editorText}
            selection={editorSelection}
            language={editorLanguage}
            onConfigure={() => {
              Logger.info('editor_v2.toolbar_configure', {
                problemId,
              });
              pushRoute('/leetcode/toolbar');
            }}
            onDismissKeyboard={dismissEditorKeyboard}
            compactSymbols={nativeCanvas && !aiEdit}
            symbolBarBackground={darkBackground}
            topRow={<ConsoleActionBar {...consoleActions} canvas={darkCanvas} backgroundColor={darkBackground} />}
          />
        )}
      >
        <KeyboardToolbarScroll
          ref={scrollRef}
          testID="ProblemEditorScroll"
          keyboardShouldPersistTaps="handled"
          {...scrollInset(tabs, nativeHeaderBottom, underlap)}
        >
          {/* A tap on the page outside the editor lowers its keyboard. The editor sits beside that Pressable and not
              inside it: a view that claims the touch responder above the WebView makes Android cancel the WebView's
              own touches (a long press, a caret drag) once the finger moves. */}
          <View style={{ flexGrow: 1 }}>
            {/* Editor (CodeMirror WebView) — fixed min-h so the ScrollView has
                something concrete to scroll past when the keyboard shrinks the
                visible area. */}
            <View testID="ProblemEditorEditorZone" style={EDITOR_ZONE}>
              <EditorInput
                document={document}
                problem={problem}
                ref={editorRef}
                testID="ProblemEditorInput"
                appearance={EDITOR_LOOK}
                onChangeText={(next) => { if (!startupInput.current?.isFocused()) updateTypedCode(next, 'page'); }}
                onSelectionChange={setEditorSelection}
                onUndoAvailabilityChange={reportUndo}
                onFocusChange={consoleFocus.editorFocusChanged}
                documentReady={editorReady}
                onHydratedChange={handleHydrated}
                onHighlighted={logSwapShift}
              />
              {startupOverlayShown && (
                <StartupOverlay
                  startup={startup}
                  text={editorText}
                  lang={lang}
                  ready={editorReady}
                  editorRef={editorRef}
                  onType={updateTypedCode}
                  metrics={overlayMetrics}
                  appearance={appearance}
                />
              )}
            </View>

            <Pressable
              accessible={false}
              onPress={dismissEditorKeyboard}
              testID="ProblemEditorTapAway"
            >
              <View style={DIFF_ROW} testID="ProblemEditorDiffRow">
                <Row align="center" distribute="between" paddingX="md" paddingTop="sm">
                  {hasEdit ? (
                    <DiffToggle
                      enabled={diffMode}
                      onToggle={handleDiffToggle}
                      testID="ProblemEditorDiffToggle"
                    />
                  ) : null}
                  {aiEdit ? <EditButtons problemId={problemId} actions={voiceActions} dismissKeyboard={dismissEditorKeyboard} /> : null}
                </Row>
              </View>

            </Pressable>
          </View>
        </KeyboardToolbarScroll>
        {!keyboard.visible ? (
          <ConsoleDock {...consoleActions} canvas={darkCanvas} backgroundColor={canvasBackground} covered={consoleOpen} />
        ) : null}
      </KeyboardToolbarTarget>
      </TabbedBody>
      {problem ? (
        <ConsoleSheet
          problem={problem}
          console={consoleState}
          colorScheme={appScheme}
          fieldError={consoleState.fieldError}
          result={<RunResult outcome={consoleState.outcome} actions={{ onShowLine: () => void consoleState.showLine(), canOpenCase: (label) => consoleState.caseIdOf(label) !== null, onOpenCase: consoleState.openCase }} />}
          footer={<ConsoleFooter {...consoleActions} canvas={darkCanvas} />}
          onSheetClosed={consoleFocus.closed}
          onSheetHidden={consoleFocus.hidden}
          editorHeightBelowNativeHeader={headerAboveEditor ? rootHeight : undefined}
          nativeHeaderBottom={nativeHeaderBottom}
        />
      ) : null}
      <SymbolBarSheet
        open={symbolBar.open}
        onOpenChange={symbolBar.onOpenChange}
        onDismiss={symbolBar.onDismiss}
        showRailStyle={false}
      />
      {consolePending ? <PendingOverlay /> : null}
      <VoiceEditLayer voiceEdit={voiceEdit} actions={voiceActions} onPick={handleVoiceApply} />
    </View>
  );
}
