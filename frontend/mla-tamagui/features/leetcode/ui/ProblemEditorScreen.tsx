import { useLifetime, useOnUnmount } from '@lib/effects';
import { useSkinTheme } from '@lib/skin';
import { useKeyboardFrame, useKeyboardStore } from '@lib/keyboard';
import { useNativeHeaderStore } from '@lib/navigation';
import { Row, Stack } from '@lib/skin/layout';
import { IconButton, KeyboardToolbarScroll, KeyboardToolbarTarget, MenuScreenHeader, PlacedInput, PlacedText, Spinner, Text, useNativeHeaderHeight, useThemeMode } from '@lib/skin/ui';
import { backOrReplace, useRouteNavigation } from './useRouteAction';
// The problem editor screen: the code editor, its keyboard rails and the console (action bar, dock, Testcase and Run Result sheet).
import { Logger } from '@lib/logging';
import { toast } from 'sonner-native';

import { useUnsavedChangesRequestStore } from '../state/unsavedChangesRequestStore';
import type { EditAlternative } from '../domain/voice/commands';
import { router, useFocusEffect } from 'expo-router';
import React from 'react';
import { BackHandler, Platform, Pressable, View, type LayoutChangeEvent, type ScrollViewInstance, useColorScheme, type TextInput } from 'react-native';

import { useLeetCodePorts } from '../state/ports';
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
import { createEditorDocument, type DocumentChange } from '../state/editor/editorDocument';
import { type Selection } from '../domain/editor/types';
import type { PageGeometry } from '../domain/ports';
import { CONTRAST_SYNTAX, gutterNumbers, highlightForOverlay, type OverlayLanguage } from '../domain/editor/overlayHighlight';
import { CANVAS_FONT_SCALE, CANVAS_GUTTER_BORDER, CANVAS_GUTTER_TEXT_END, CANVAS_GUTTER_WIDTH, CANVAS_LINE_HEIGHT_SCALE, CANVAS_LINE_INSET, CANVAS_LINE_INSET_END } from '../domain/editor/canvasMetrics';
import type { BlocksSource } from './blocks/BlockView';
import { EditorHelperRails } from './editor/helperbars/EditorHelperRails';
import { compactVoiceError } from '../domain/voiceEditIdentity';
import { useVoiceApply } from '../state/useVoiceApply';
import { useVoiceEdit } from '../state/useVoiceEdit';
import { useLeetCodeAuthStore } from '../state/authStore';
import { useCodeHistoryRequestStore } from '../state/codeHistoryRequestStore';
import { useCodeHistoryStore } from '../state/codeHistoryStore';
import { useResetCodeRequestStore } from '../state/resetCodeRequestStore';

import { AlternativePicker } from './AlternativePicker';
import { DiffToggle } from './DiffToggle';
import { VoiceRecordingToolbar } from './VoiceRecordingToolbar';
import { VoiceReviewSheet } from './VoiceReviewSheet';
import { useEditorAppearance } from './editor/useEditorAppearance';
import { EDITOR_LANGUAGES, editorLanguageMenu, type EditorLanguage } from './editor-header/editorLanguageMenu';
import { editorHeaderSpec } from './editor-header/editorHeaderSpec';
import { editorSettingsMenu } from './editor-settings/editorSettingsMenu';
import { SymbolBarSheet } from './editor-settings/SymbolBarSheet';
import { railStyleMenu } from './editor-settings/railStyleMenu';
import { useSymbolBarStore } from '../state/editor/symbolBarStore';
import { useCodeDrafts, type CodeDraftSession } from '../state/editor/useCodeDrafts';
import { useEditorPreferencesStore } from '../state/editor/editorPreferencesStore';
import { useConsole } from '../state/console/useConsole';
import { EDITOR_ZONE_MIN_HEIGHT } from '../domain/console/layout';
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
const iosCanvas = Platform.OS === 'ios';
// The iOS editor look is the reference: Android takes it too, and only the web page keeps its own.
const nativeCanvas = Platform.OS !== 'web';
// Only Android's editor answers the blur sent as the console opens with a focus event; the web page and iOS do not.
const consoleOpenFocusGraceMs = () => (Platform.OS === 'android' ? 1000 : 0);
const OVERLAY_TEXT_LEFT = CANVAS_GUTTER_WIDTH + CANVAS_LINE_INSET;
// The coloured layer does not scroll with the input under it, so only a document that fits the screen gets one.
const OVERLAY_HIGHLIGHT_MAX_CHARS = 3000;

const subscribeNever = () => () => undefined;
// False while the web export's prerendered page hydrates (it has no problem yet), true from the next render on and always on a phone.
const useHydrated = () => React.useSyncExternalStore(subscribeNever, () => true, () => false);

export type WorkspaceEditorHandle = PlanEditor & { leaveCodeTab: () => void };

type EditorScreenProps = {
  id?: string;
  seed?: string;
  lang?: EditorLanguage;
  workspaceRef?: React.Ref<WorkspaceEditorHandle>;
  underlapNativeHeader?: boolean;
  onConsoleOpenChange?: (open: boolean) => void;
  onBlocksSource?: (source: BlocksSource) => void;
};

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
  underlapNativeHeader = false,
  onConsoleOpenChange,
  onBlocksSource,
  drafts,
}: EditorScreenProps & { drafts?: CodeDraftSession }) {
  const { colors } = useSkinTheme();
  const { leave, pushRoute } = useRouteNavigation();
  const { gateway, runner, libraryContent } = useLeetCodePorts();
  const problem = React.useMemo(() => id ? libraryContent.problem(id) : undefined, [id, libraryContent]);

  const [document] = React.useState(() => {
    const language = initialLang ?? 'python3';
    return createEditorDocument(language, drafts?.read(language) ?? (seed || pickStarterCode(problem?.starterCode, language)));
  });
  const { language: lang, text: editorText } = React.useSyncExternalStore(document.subscribe, document.getSnapshot, document.getSnapshot);
  const editorLanguage = toEditorLanguage(lang) ?? 'python';
  const [editorReady, setEditorReady] = React.useState(false);
  useFocusEffect(React.useCallback(() => {
    if (!editorReady) return;
    // A hidden WebView starting freezes a slow Android UI thread, so it waits until the editor has settled.
    const timer = setTimeout(() => runner.warmUp?.(lang), 1500);
    return () => clearTimeout(timer);
  }, [editorReady, lang, runner]));
  const [canUndo, setCanUndo] = React.useState(false);
  const [editorSelection, setEditorSelection] = React.useState<Selection>({
    start: 0,
    end: 0,
  });

  const startupInput = React.useRef<React.ComponentRef<typeof TextInput>>(null);
  const startupLanguage = React.useRef<EditorLanguage | null>(null);
  const startupSelection = React.useRef<Selection>({ start: 0, end: 0 });
  // The native input owns its buffer until blur.
  const [startupFocused, setStartupFocused] = React.useState(false);
  const editorRef = React.useRef<EditorInputHandle>(null);
  const publishBlocksSource = React.useCallback((next: EditorLanguage, ready: boolean) => {
    onBlocksSource?.({
      editor: ready ? editorRef.current?.api() ?? null : null,
      language: toEditorLanguage(next) ?? 'python',
      ready,
    });
  }, [onBlocksSource]);
  const mountedAt = React.useRef(Date.now());
  const overlayHeight = React.useRef(0);
  const overlayWasShown = React.useRef(iosCanvas);
  const trackStartupOverlay = React.useCallback((ready: boolean, focused: boolean) => {
    if (iosCanvas && (!ready || focused)) overlayWasShown.current = true;
    else if (overlayWasShown.current) {
      overlayWasShown.current = false;
      Logger.info('editor.startup_overlay.hidden', { sinceScreenMountMs: Date.now() - mountedAt.current });
    }
  }, []);
  const handleHydrated = React.useCallback((ready: boolean) => {
    setEditorReady(ready);
    trackStartupOverlay(ready, startupFocused);
    publishBlocksSource(lang, ready);
  }, [lang, publishBlocksSource, startupFocused, trackStartupOverlay]);
  const editorFocusedRef = React.useRef(false);
  const refocusAfterConsole = React.useRef(false);
  const consoleOpenedAt = React.useRef(0);
  // The editor's focus lives in a WebView that React Native does not track, so Keyboard.dismiss() and the scroll view's
  // tap-away reach nothing; the editor is told to blur itself.
  const dismissEditorKeyboard = React.useCallback(() => {
    Logger.debug('editor_v2.keyboard_dismiss', { problemId: problem?.id });
    startupInput.current?.blur();
    editorRef.current?.blur();
  }, [problem?.id]);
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
    runner,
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
  const nativeEditorHeader = useNativeHeaderStore((state) => state.enabled) && iosCanvas;
  const measuredHeaderHeight = useNativeHeaderHeight();
  const nativeHeaderBottom = nativeEditorHeader && underlapNativeHeader && measuredHeaderHeight
    ? measuredHeaderHeight
    : undefined;
  const [rootHeight, setRootHeight] = React.useState(0);
  const startupOverlayShown = iosCanvas && (!editorReady || startupFocused);
  const handleOpenConsole = React.useCallback(() => {
    refocusAfterConsole.current = nativeCanvas && keyboard.visible && editorFocusedRef.current;
    consoleOpenedAt.current = Date.now();
    dismissEditorKeyboard();
    openConsole('testcase');
  }, [dismissEditorKeyboard, keyboard.visible, openConsole]);
  const refocusWhenHidden = React.useRef(false);
  const handleConsoleClosed = React.useCallback(() => {
    closeConsole('sheet');
    refocusWhenHidden.current = refocusAfterConsole.current;
    refocusAfterConsole.current = false;
  }, [closeConsole]);
  // Android keeps its keyboard up under the blurred editor and drops it as the sheet leaves, so the editor is focused only once the sheet is gone.
  // The page still counts the editor as focused (only the keyboard went), so a plain focus() is a no-op: let go first.
  const reclaimEditorFocus = React.useCallback(() => {
    editorRef.current?.blur();
    setTimeout(() => editorRef.current?.focus(), 80);
  }, []);
  const refocusOnKeyboardHide = React.useRef(false);
  const handleConsoleHidden = React.useCallback(() => {
    if (!refocusWhenHidden.current) return;
    refocusWhenHidden.current = false;
    reclaimEditorFocus();
    // The keyboard's own drop can land after this focus and take it down with it: the first hide inside a second is answered once.
    refocusOnKeyboardHide.current = true;
    setTimeout(() => { refocusOnKeyboardHide.current = false; }, 1000);
  }, [reclaimEditorFocus]);
  useLifetime(() => useKeyboardStore.subscribe((state, previous) => {
    if (state.visible || !previous.visible || !refocusOnKeyboardHide.current) return;
    refocusOnKeyboardHide.current = false;
    reclaimEditorFocus();
  }));
  const handleResetCases = React.useCallback(() => {
    resetCases();
    toast('Testcases reset');
  }, [resetCases]);
  const hydrated = useHydrated();
  const { run: runConsole } = consoleState;
  const consoleActions = {
    onOpen: handleOpenConsole,
    onReset: handleResetCases,
    onRun: () => void runConsole('run'),
    onSubmit: () => void runConsole('submit'),
    pending: consolePending !== null,
    noCases: hydrated && !consoleState.hasBundled,
    noSelectedCase: hydrated && !consoleState.selected,
  };
  const [diffMode, setDiffMode] = React.useState(false);
  // whether a voice or plan edit has left a mark: the editor holds the mark and the range, the screen only the toggle
  const [hasEdit, setHasEdit] = React.useState(false);
  const isLoggedIn = useLeetCodeAuthStore((s) => s.isLoggedIn);
  const username = useLeetCodeAuthStore((s) => s.username);
  const clearCredentials = useLeetCodeAuthStore((s) => s.clearCredentials);
  const recordSnapshot = useCodeHistoryStore((s) => s.record);
  const historyCount = useCodeHistoryStore(
    (s) => s.snapshots.filter((snap) => snap.problemId === problem?.id).length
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
    problemId: problem?.id ?? null,
    readBasis: editorTarget.basis,
  });

  const isDirty = editorText !== pickStarterCode(problem?.starterCode, lang);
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
    saveDraft?.(language, code === pickStarterCode(problem?.starterCode, language) ? null : code);
  }, [document, lang, problem?.starterCode, saveDraft]);
  const requestUnsavedChanges = useUnsavedChangesRequestStore((s) => s.request);

  // Only a language the problem has a starter for: without one the buffer would be another language's code under this one's name
  const availableLanguages = React.useMemo(
    () => EDITOR_LANGUAGES.filter((candidate) => problem?.starterCode?.[candidate] !== undefined),
    [problem?.starterCode]
  );

  const handleLanguageChange = React.useCallback(
    (nextLang: EditorLanguage) => {
      if (!availableLanguages.includes(nextLang)) {
        Logger.warn('editor_v2.language_change.refused', { to: nextLang, problemId: problem?.id });
        return;
      }
      Logger.info('editor_v2.language_change', {
        from: lang,
        to: nextLang,
        problemId: problem?.id,
      });
      startupLanguage.current = null;
      startupInput.current?.blur();
      setStartupFocused(false);
      trackStartupOverlay(editorReady, false);
      snapshot('language-switch');
      setCanUndo(false);
      document.setDocument(nextLang, readDraft?.(nextLang) ?? pickStarterCode(problem?.starterCode, nextLang));
      publishBlocksSource(nextLang, editorReady);
      clearConsoleResult();
      runner.warmUp?.(nextLang);
    },
    [availableLanguages, lang, problem?.id, problem?.starterCode, snapshot, clearConsoleResult, runner, readDraft, editorReady, publishBlocksSource, document, trackStartupOverlay]
  );

  const handleFormat = React.useCallback(async () => {
    try {
      const formatted = await gateway.format({ lang, code: editorText });
      snapshot('format');
      updateCode(formatted);
      Logger.info('editor_v2.format.result', {
        length: formatted.length,
        problemId: problem?.id,
      });
      toast.success('Formatted', {
        description: `${formatted.split('\n').length} lines · saved to history`,
      });
    } catch (err) {
      Logger.withError(err)
        .withMetadata({ problemId: problem?.id })
        .error('editor_v2.format.error');
      toast.error('Format failed', {
        description:
          err instanceof Error ? err.message : 'The formatter did not respond.',
      });
    }
  }, [editorText, gateway, problem, lang, snapshot, updateCode]);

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
  const { apply: applyVoice, applyAutomatic, applyAt } = useVoiceApply({ target: editorTarget, voiceEdit, snapshot: snapshotCode, problemId: problem?.id });
  const handleVoiceApply = React.useCallback(
    (alt: EditAlternative) => {
      void applyVoice(alt).then(showEdit);
    },
    [applyVoice, showEdit]
  );

  React.useImperativeHandle(workspaceRef, () => ({
    language: lang,
    basis: editorTarget.basis,
    applyEdit: async (alt, basis) => {
      const outcome = await applyAt(alt, basis, 'plan-edit');
      showEdit(outcome);
      return outcome;
    },
    leaveCodeTab: () => closeConsole('plan-tab'),
  }), [lang, editorTarget, applyAt, showEdit, closeConsole]);

  const handleDiffToggle = React.useCallback(
    (enabled: boolean) => {
      Logger.info('editor_v2.diff_toggle', { enabled, problemId: problem?.id });
      setDiffMode(enabled);
      editorRef.current?.setEditMarkHidden(!enabled);
    },
    [problem?.id]
  );

  const handleVoiceStart = React.useCallback(async () => {
    Logger.info('editor_v2.voice_start', { problemId: problem?.id });
    closeConsole('voice');
    await voiceEdit.start();
  }, [voiceEdit, problem?.id, closeConsole]);

  const handleTextEditStart = React.useCallback(() => {
    Logger.info('editor_v2.text_edit_start', { problemId: problem?.id });
    closeConsole('voice');
    voiceEdit.startTextEdit();
  }, [voiceEdit, problem?.id, closeConsole]);

  const handleVoiceStop = React.useCallback(async () => {
    Logger.info('editor_v2.voice_stop', { problemId: problem?.id });
    await voiceEdit.stop();
  }, [voiceEdit, problem?.id]);

  const handleVoiceCancel = React.useCallback(() => {
    Logger.info('editor_v2.voice_cancel', { problemId: problem?.id });
    voiceEdit.cancel();
  }, [voiceEdit, problem?.id]);

  const { dismiss: dismissVoice } = voiceEdit;
  const handleVoiceDismiss = React.useCallback(() => {
    Logger.info('editor_v2.voice_dismiss', { problemId: problem?.id });
    dismissVoice();
  }, [dismissVoice, problem?.id]);

  const handleVoiceReRecord = React.useCallback(() => {
    Logger.info('editor_v2.voice_re_record', { problemId: problem?.id });
    voiceEdit.reRecord();
    void handleVoiceStart();
  }, [voiceEdit, problem?.id, handleVoiceStart]);

  const handleVoiceConfirmSend = React.useCallback(async () => {
    Logger.info('editor_v2.voice_confirm_send', { problemId: problem?.id });
    const planned = await voiceEdit.confirmSend();
    if (planned && editorRef.current) showEdit(await applyAutomatic(planned));
  }, [applyAutomatic, showEdit, voiceEdit, problem?.id]);

  const problemSubtitle = problem
    ? `${problem.category} · ${problem.difficulty[0]?.toUpperCase()}${problem.difficulty.slice(1)}`
    : undefined;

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
  const overlayFontSize = fontSize * CANVAS_FONT_SCALE;
  const overlayLineHeight = lineHeightFor(fontSize) * CANVAS_LINE_HEIGHT_SCALE;
  // What moves when the editor page replaces the startup overlay: the text's left edge, its first line, the line height and how far the text wraps.
  const logSwapShift = React.useCallback((page: PageGeometry) => {
    if (!iosCanvas || overlayHeight.current === 0) return;
    const lineHeight = overlayLineHeight;
    Logger.info('editor.swap.shift', {
      textLeftDx: page.textLeft - OVERLAY_TEXT_LEFT,
      firstLineTopDy: page.firstLineTop,
      lineHeightDy: page.lineHeight - lineHeight,
      contentHeightDy: page.contentHeight - overlayHeight.current,
      overlayLines: Math.round(overlayHeight.current / lineHeight),
      pageLines: Math.round(page.contentHeight / page.lineHeight),
      pageFont: `${page.fontFamily} ${page.fontSize}`,
      overlayFont: `Menlo ${overlayFontSize}`,
      gutterDx: page.gutterWidth - CANVAS_GUTTER_WIDTH,
    });
  }, [overlayFontSize, overlayLineHeight]);
  const tabSize = useEditorPreferencesStore((s) => s.tabSize);
  const wrap = useEditorPreferencesStore((s) => s.wrap);
  const whitespace = useEditorPreferencesStore((s) => s.whitespace);
  const setFontSize = useEditorPreferencesStore((s) => s.setFontSize);
  const setTabSize = useEditorPreferencesStore((s) => s.setTabSize);
  const setWrap = useEditorPreferencesStore((s) => s.setWrap);
  const setWhitespace = useEditorPreferencesStore((s) => s.setWhitespace);
  const railStyle = useSymbolBarStore((state) => state.railStyle);
  const setRailStyle = useSymbolBarStore((state) => state.setRailStyle);
  const [symbolBarOpen, setSymbolBarOpen] = React.useState(false);
  const refocusAfterSheetRef = React.useRef(false);
  const handleSymbolBarOpen = React.useCallback(() => {
    Logger.info('editor_v2.symbol_bar.open', { problemId: problem?.id });
    refocusAfterSheetRef.current = editorFocusedRef.current;
    dismissEditorKeyboard();
    setSymbolBarOpen(true);
  }, [dismissEditorKeyboard, problem?.id]);
  const restoreAfterSymbolBar = React.useCallback(() => {
    if (!refocusAfterSheetRef.current) return;
    refocusAfterSheetRef.current = false;
    editorRef.current?.focus();
  }, []);
  const handleSymbolBarOpenChange = React.useCallback((open: boolean) => {
    setSymbolBarOpen(open);
    if (!open && !iosCanvas) restoreAfterSymbolBar();
  }, [restoreAfterSymbolBar]);

  const handleBack = () => {
    Logger.info('editor.back', {
      problemId: problem?.id,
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
        problemId: problem?.id ?? '',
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
    Logger.info('editor_v2.info_tap', { problemId: problem?.id });
    dismissEditorKeyboard();
    if (problem) pushRoute(`/leetcode/${problem.id}/description`);
  };

  const handleHistory = () => {
    Logger.info('editor_v2.history_tap', { problemId: problem?.id, count: historyCount });
    dismissEditorKeyboard();
    if (!problem) return;
    // Register the restore target BEFORE pushing: the sheet
    // is its own route, so it shares no React tree with this
    // screen and needs a restore target.
    leave(() => {
      useCodeHistoryRequestStore.getState().request({
        problemId: problem.id,
        onRestore: (code, language) => {
          snapshot('reset');
          editorRef.current?.setTextAndSelection(code, { start: code.length, end: code.length });
          updateCode(code, language as EditorLanguage);
          if (language !== lang) {
            publishBlocksSource(language as EditorLanguage, editorReady);
          }
        },
      });
      router.push(`/leetcode/${problem.id}/history`);
    });
  };

  const handleLogin = () => {
    if (isLoggedIn) {
      Logger.info('editor_v2.logout_tap', { problemId: problem?.id });
      clearCredentials();
      return;
    }
    Logger.info('editor_v2.login_tap', { problemId: problem?.id });
    pushRoute('/leetcode/login');
  };

  // Off by default, the code stays wired: see domain/featureFlags.ts.
  const editButtons = (
    <>
        <IconButton
          testID="ProblemEditorTextEditStartButton"
          icon="pencil"
          variant="primary"
          accessibilityLabel="Type an edit instruction"
          onPress={() => {
            Logger.info('editor_v2.text_edit_button.tap', {
              problemId: problem?.id,
            });
            dismissEditorKeyboard();
            handleTextEditStart();
          }}
        />
        <IconButton
          testID="ProblemEditorVoiceStartButton"
          icon="mic"
          variant="primary"
          accessibilityLabel="Start voice edit"
          onPress={() => {
            Logger.info('editor_v2.voice_start_button.tap', {
              problemId: problem?.id,
            });
            dismissEditorKeyboard();
            void handleVoiceStart();
          }}
        />
    </>
  );

  const { backgroundColor, palette, syntaxPalette, isDark } = useEditorAppearance(nativeCanvas);
  // The startup overlay shows the code in the page's colours (dark contrast palette), so they do not appear only when the page replaces it.
  const overlayLanguage: OverlayLanguage | null = lang.startsWith('python') ? 'python' : lang === 'javascript' ? 'javascript' : null;
  const [overlayGutter, setOverlayGutter] = React.useState<string | null>(null);
  const overlayTokens = React.useMemo(
    () => (startupOverlayShown && iosCanvas && isDark && syntaxPalette === 'contrast' && overlayLanguage && editorText.length <= OVERLAY_HIGHLIGHT_MAX_CHARS
      ? highlightForOverlay(editorText, overlayLanguage)
      : null),
    [startupOverlayShown, isDark, syntaxPalette, overlayLanguage, editorText]
  );
  // Keep the middle of the first editable line below the native bar's touch region.
  const underlap = Math.min(MAX_EDITOR_HEADER_UNDERLAP, Math.floor((lineHeightFor(fontSize) - 1) / 2));
  const appThemeMode = useThemeMode();
  const systemScheme = useColorScheme();
  const appScheme = appThemeMode === 'system' ? systemScheme ?? 'light' : appThemeMode;
  const canvasBackground = nativeCanvas && appScheme === palette.appearance ? backgroundColor : undefined;
  const darkCanvas = nativeCanvas && appScheme === 'dark' && palette.appearance === 'dark';
  const headerSpec = editorHeaderSpec({
    title: problem?.title ?? 'Problem',
    subtitle: problemSubtitle,
    historyCount,
    isLoggedIn,
    username,
    busy: consolePending !== null,
    workspace: {
      saveStatus: draftStatus ?? (isDirty ? 'unsaved' : 'saved'),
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
            onSymbolBar: handleSymbolBarOpen,
            onFormat: () => {
              Logger.info('editor_v2.format.tap', { problemId: problem?.id, from: 'settings_menu' });
              void handleFormat();
            },
          }
        ),
    onBack: handleBack,
    onInfo: handleInfo,
    onUndo: nativeCanvas && canUndo ? () => editorRef.current?.undo() : undefined,
    onHistory: handleHistory,
    onLogin: handleLogin,
    onResetCode: handleResetCode,
  });

  return (
    <View testID="ProblemEditorScreen" onLayout={(event: LayoutChangeEvent) => setRootHeight(Math.round(event.nativeEvent.layout.height))} style={[{ flex: 1, backgroundColor: colors.bgBase }, { backgroundColor: canvasBackground }]}>
      <MenuScreenHeader {...headerSpec} glass transparent={nativeHeaderBottom !== undefined} placement="navigator" />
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
                problemId: problem?.id,
              });
              pushRoute('/leetcode/toolbar');
            }}
            onDismissKeyboard={dismissEditorKeyboard}
            compactSymbols={nativeCanvas && !aiEdit}
            symbolBarBackground={darkCanvas ? canvasBackground : undefined}
            topRow={<ConsoleActionBar {...consoleActions} canvas={darkCanvas} backgroundColor={darkCanvas ? canvasBackground : undefined} />}
          />
        )}
      >
        <KeyboardToolbarScroll
          ref={scrollRef}
          testID="ProblemEditorScroll"
          keyboardShouldPersistTaps="handled"
          {...(nativeHeaderBottom === undefined ? {} : {
            contentInsetAdjustmentBehavior: 'never' as const,
            contentContainerStyle: { paddingTop: Math.max(0, nativeHeaderBottom - underlap) },
          })}
        >
          {/* A tap on the page outside the editor lowers its keyboard. The editor sits beside that Pressable and not
              inside it: a view that claims the touch responder above the WebView makes Android cancel the WebView's
              own touches (a long press, a caret drag) once the finger moves. */}
          <View style={{ flexGrow: 1 }}>
            {/* Editor (CodeMirror WebView) — fixed min-h so the ScrollView has
                something concrete to scroll past when the keyboard shrinks the
                visible area. */}
            <View testID="ProblemEditorEditorZone" style={{ flex: 1, minHeight: EDITOR_ZONE_MIN_HEIGHT, paddingHorizontal: nativeCanvas ? 0 : 13, paddingVertical: nativeCanvas ? 0 : 7 }}>
              <EditorInput
                document={document}
                problem={problem}
                ref={editorRef}
                testID="ProblemEditorInput"
                appearance={nativeCanvas ? 'canvas' : 'panel'}
                onChangeText={(next) => { if (!startupInput.current?.isFocused()) updateTypedCode(next, 'page'); }}
                onSelectionChange={setEditorSelection}
                onUndoAvailabilityChange={nativeCanvas ? setCanUndo : undefined}
                onFocusChange={(focused) => {
                  editorFocusedRef.current = focused;
                  // Android's editor answers our own blur with a focus event; only a later one is the person's tap.
                  if (focused && Date.now() - consoleOpenedAt.current > consoleOpenFocusGraceMs()) closeConsole('editor-focus');
                }}
                documentReady={editorReady}
                onHydratedChange={handleHydrated}
                onHighlighted={logSwapShift}
              />
              {startupOverlayShown && (
                <View style={{ flexDirection: 'row', position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, backgroundColor }}>
                  <PlacedText accessible={false} style={[{ fontSize: overlayFontSize, color: colors.textPrimary, width: CANVAS_GUTTER_WIDTH, paddingRight: CANVAS_GUTTER_TEXT_END + CANVAS_GUTTER_BORDER, textAlign: 'right', opacity: 0.55, fontFamily: 'Menlo, Courier, monospace', lineHeight: overlayLineHeight }, { color: palette.defaultText }]}>
                    {overlayTokens && overlayGutter ? overlayGutter : editorText.split('\n', 40).map((_, index) => index + 1).join('\n')}
                  </PlacedText>
                  <View style={{ flex: 1 }}>
                  {overlayTokens ? (
                    <PlacedText accessible={false} pointerEvents="none" allowFontScaling={false}
                      onTextLayout={(event) => {
                        const rows = event.nativeEvent.lines.map((line) => line.text);
                        Logger.info('editor.startup_overlay.layout', { lines: rows.length, first: rows.slice(0, 4).map((row) => JSON.stringify(row)).join(' | ') });
                        setOverlayGutter(gutterNumbers(rows));
                      }}
                      style={{ position: 'absolute', top: 0, left: 0, right: 0, paddingLeft: CANVAS_LINE_INSET, paddingRight: CANVAS_LINE_INSET_END, fontFamily: 'Menlo', fontSize: overlayFontSize, lineHeight: overlayLineHeight, color: CONTRAST_SYNTAX.text }}>
                      {overlayTokens.map((token, index) => <PlacedText key={index} style={{ color: CONTRAST_SYNTAX[token.kind] }}>{token.text}</PlacedText>)}
                    </PlacedText>
                  ) : null}
                  <PlacedInput ref={startupInput} testID="ProblemEditorStartupInput" accessibilityLabel="Code editor" multiline
                    autoCapitalize="none" autoCorrect={false} spellCheck={false} value={editorText}
                    onFocus={() => { startupLanguage.current = lang; setStartupFocused(true); trackStartupOverlay(editorReady, true); }}
                    onEndEditing={({ nativeEvent }) => {
                      if (startupLanguage.current !== lang) return;
                      startupLanguage.current = null;
                      editorRef.current?.setTextAndSelection(nativeEvent.text, startupSelection.current, false);
                      updateTypedCode(nativeEvent.text, 'screen');
                      setStartupFocused(false);
                      trackStartupOverlay(editorReady, false);
                    }}
                    onContentSizeChange={({ nativeEvent }) => { overlayHeight.current = nativeEvent.contentSize.height; }}
                    onChangeText={(next) => updateTypedCode(next, 'startup')}
                    onSelectionChange={({ nativeEvent }) => { startupSelection.current = nativeEvent.selection; }}
                    style={{ flex: 1, padding: 0, paddingLeft: CANVAS_LINE_INSET, paddingRight: CANVAS_LINE_INSET_END, fontFamily: 'Menlo', fontSize: overlayFontSize, lineHeight: overlayLineHeight,
                      color: overlayTokens ? 'transparent' : palette.defaultText, textAlignVertical: 'top' }}
                    selectionColor={overlayTokens ? CONTRAST_SYNTAX.text : undefined} />
                  </View>
                </View>
              )}
            </View>

            <Pressable
              accessible={false}
              onPress={dismissEditorKeyboard}
              testID="ProblemEditorTapAway"
            >
              {/* the row held the language picker off iOS, where it is empty and was 7 points tall: the baselines have it so */}
              <View style={{ minHeight: nativeCanvas ? 7 : 30 }} testID="ProblemEditorDiffRow">
                <Row align="center" distribute="between" paddingX="md" paddingTop="sm">
                  {hasEdit ? (
                    <DiffToggle
                      enabled={diffMode}
                      onToggle={handleDiffToggle}
                      testID="ProblemEditorDiffToggle"
                    />
                  ) : null}
                  {aiEdit ? <Row gap="sm">{editButtons}</Row> : null}
                </Row>
              </View>

            </Pressable>
          </View>
        </KeyboardToolbarScroll>
        {!keyboard.visible ? (
          <ConsoleDock {...consoleActions} canvas={darkCanvas} backgroundColor={canvasBackground} covered={consoleOpen} />
        ) : null}
      </KeyboardToolbarTarget>
      {problem ? (
        <ConsoleSheet
          problem={problem}
          console={consoleState}
          colorScheme={appScheme}
          fieldError={consoleState.fieldError}
          result={<RunResult outcome={consoleState.outcome} actions={{ onShowLine: () => void consoleState.showLine(), canOpenCase: (label) => consoleState.caseIdOf(label) !== null, onOpenCase: consoleState.openCase }} />}
          footer={<ConsoleFooter {...consoleActions} canvas={darkCanvas} />}
          onSheetClosed={handleConsoleClosed}
          onSheetHidden={handleConsoleHidden}
          editorHeightBelowNativeHeader={nativeEditorHeader && nativeHeaderBottom === undefined ? rootHeight : undefined}
          nativeHeaderBottom={nativeHeaderBottom}
        />
      ) : null}
      <SymbolBarSheet
        open={symbolBarOpen}
        onOpenChange={handleSymbolBarOpenChange}
        onDismiss={restoreAfterSymbolBar}
        showRailStyle={false}
      />
      {consolePending ? <PendingOverlay /> : null}
      {voiceEdit.state.phase === 'planning' ? (
        <View testID="ProblemEditorVoiceProcessing" style={[{ flexDirection: 'row', position: 'absolute', bottom: 80, left: 18, right: 18, padding: 13, gap: 7, borderRadius: 7, borderWidth: 1, borderColor: colors.borderSubtle, backgroundColor: colors.bgBase, alignItems: 'center' }]}>
          <Spinner size="small" testID="ProblemEditorVoiceProcessingSpinner" />
          <Text variant="small" testID="ProblemEditorVoiceProcessingText">
            Thinking…
          </Text>
        </View>
      ) : null}
      {voiceEdit.state.phase === 'transcribing' ||
      voiceEdit.state.phase === 'reviewing' ? (
        <VoiceReviewSheet
          mode={voiceEdit.state.source === 'text' ? 'text' : 'voice'}
          recordingUri={voiceEdit.state.recordingUri}
          transcript={voiceEdit.state.transcript}
          onTranscriptChange={voiceEdit.updateTranscript}
          onReRecord={handleVoiceReRecord}
          onCancel={handleVoiceCancel}
          onSend={() => { void handleVoiceConfirmSend(); }}
          testID="ProblemEditorVoiceReviewSheet"
        />
      ) : null}
      {voiceEdit.state.phase === 'choosing' ? (
        <AlternativePicker
          transcript={voiceEdit.state.transcript ?? ''}
          alternatives={voiceEdit.state.alternatives}
          onSelect={handleVoiceApply}
          onDismiss={handleVoiceDismiss}
          testID="ProblemEditorAlternativePicker"
        />
      ) : null}
      {voiceEdit.state.phase === 'error' ? (
        <Pressable onPress={handleVoiceDismiss} role="button" accessibilityLabel="Dismiss voice edit error" testID="ProblemEditorVoiceErrorBanner" style={({ pressed }) => ({ position: 'absolute', bottom: 80, left: 18, right: 18, padding: 13, borderRadius: 7, borderWidth: 1, borderColor: colors.statusRed, backgroundColor: colors.dangerSurface, opacity: pressed ? 0.7 : 1 })}>
          <Text
            variant="small"
            tone="danger"
            testID="ProblemEditorVoiceErrorText"
          >
            {compactVoiceError(voiceEdit.state.error)}
          </Text>
          <Text variant="muted" testID="ProblemEditorVoiceErrorHint">
            Tap to dismiss
          </Text>
        </Pressable>
      ) : null}
      {voiceEdit.state.phase === 'recording' ? (
        <View testID="ProblemEditorVoiceOverlay" style={[{ position: 'absolute', bottom: 0, left: 0, right: 0, paddingHorizontal: 13, paddingTop: 7, paddingBottom: 18, borderTopWidth: 1, borderColor: colors.borderSubtle, backgroundColor: colors.bgBase }]}>
          <VoiceRecordingToolbar
            isRecording
            durationMs={voiceEdit.durationMs}
            amplitudes={voiceEdit.amplitudes}
            onCancel={handleVoiceCancel}
            onSend={handleVoiceStop}
            testID="ProblemEditorVoiceToolbar"
          />
        </View>
      ) : null}
    </View>
  );
}
