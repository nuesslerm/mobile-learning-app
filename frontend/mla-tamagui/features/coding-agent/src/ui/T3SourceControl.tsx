import { RcaUnavailable, WorktreeMissing } from '../domain/t3Mobile';
import { BackHandler, Linking, Platform, View } from 'react-native';
import { type SourceCommit } from '@lib/skin';
import { SourceControl } from '@lib/skin/ui';
import { Logger } from '@lib/logging';
import { useCallback, useMemo, useRef, useState, type ComponentRef } from 'react';
import {
  CheckoutHeadChanged,
  parsePullRequestReference,
  type CheckoutBranches,
  type CheckoutHistory,
  type HistoryCursor,
} from '../domain/checkoutHistory';
import { buildMobileDiffLines } from '../domain/diff/mobile-diff-lines';
import type { Pairing } from '../domain/mobile';
import type { T3MobilePort } from '../domain/t3Mobile';
import type { CheckoutRow } from '../domain/workspaceCatalog';
import { useCheckoutChanges, useCheckoutCommit, useCheckoutFile, useCheckoutPullRequest } from '../state/sourceControlQueries';

type SourceControlProps = {
  api: T3MobilePort;
  pair: Pairing;
  checkout: CheckoutRow;
  backLabel?: string;
  onBack: (branchMayHaveChanged: boolean) => void;
};

export function T3SourceControl(props: SourceControlProps) {
  return <CheckoutSourceControl key={props.checkout.id} {...props} />;
}

function CheckoutSourceControl({ api, pair, checkout, backLabel, onBack }: SourceControlProps) {
  const [page, setPage] = useState<'changes' | 'commits' | 'detail'>('changes');
  const [tab, setTab] = useState<'changes' | 'pr'>('changes');
  const target = { api, pair, checkoutId: checkout.id };
  const pr = useCheckoutPullRequest(target, tab === 'pr');
  const [prOpenError, setPrOpenError] = useState<string>();
  const pullRequest = pr.isFetching ? undefined : pr.data;
  const prError = prOpenError ?? (pr.isError ? 'Could not load pull request.' : undefined);
  const [selected, setSelected] = useState<SourceCommit>();
  const { result: comparison, remember: rememberChanges } = useCheckoutChanges(target, page === 'changes');
  const selectedCommit = useCheckoutCommit(target, page === 'detail' ? selected?.sha : undefined);
  const changes = comparison.data;
  const detail = selectedCommit.isFetching ? undefined : selectedCommit.data;
  const currentPage = page === 'detail' ? selectedCommit : comparison;
  const busy = currentPage.isFetching || currentPage.isPending;
  const cause = currentPage.error;
  const notice = cause
    ? cause instanceof WorktreeMissing || cause instanceof RcaUnavailable ? cause.message : 'Could not load changes.'
    : undefined;
  const [fileIndex, selectFile] = useState<number>();
  const [viewed, setViewed] = useState<Set<string>>(new Set());
  const files = page === 'detail' ? detail?.files : changes?.comparison?.files;
  const file = fileIndex === undefined ? undefined : files?.[fileIndex];
  const head = page === 'detail' ? selected?.sha : changes?.head;
  const base =
    page === 'detail' ? selected?.parent : changes?.comparison?.baseOid;
  const scope = page === 'detail' ? selected?.sha : changes?.head;
  const viewedKey = (path: string) => JSON.stringify([scope, base, path]);
  const fileRequest = file && head && (page !== 'changes' || base)
    ? { head, base: base ?? undefined, path: file.path, oldPath: file.orig_path }
    : undefined;
  const fileQuery = useCheckoutFile(target, fileRequest);
  const fileData = fileQuery.isFetching ? undefined : fileQuery.data;
  const fileError = !!file && (!fileRequest || fileQuery.isError);
  function openFile(index: number) {
    if (index !== fileIndex) selectFile(index);
  }
  const lines = useMemo(
    () =>
      fileData?.kind === 'text'
        ? buildMobileDiffLines(fileData.original ?? '', fileData.modified ?? '')
            .lines
        : undefined,
    [fileData]
  );
  function mark(path: string, value: boolean) {
    setViewed((previous) => {
      const next = new Set(previous);
      if (value) next.add(viewedKey(path));
      else next.delete(viewedKey(path));
      return next;
    });
  }
  const refreshCatalogOnExit = useRef(false);
  const switchPending = useRef(false);
  const exitAfterSwitch = useRef(false);
  const back = useCallback(() => {
    if (fileIndex !== undefined) selectFile(undefined);
    else if (page === 'detail') setPage('commits');
    else if (page === 'commits') setPage('changes');
    else if (switchPending.current) exitAfterSwitch.current = true;
    else onBack(refreshCatalogOnExit.current);
  }, [fileIndex, page, onBack]);
  const request = useRef<AbortController | undefined>(undefined);
  const [history, setHistory] = useState<CheckoutHistory>();
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string>();
  const load = useCallback(
    async (cursor: HistoryCursor | null) => {
      if (cursor && request.current) return;
      request.current?.abort();
      const controller = new AbortController();
      request.current = controller;
      setError(undefined);
      setLoading(!cursor);
      setLoadingMore(!!cursor);
      try {
        let page: CheckoutHistory;
        try {
          page = await api.checkoutHistory(
            pair,
            checkout.id,
            cursor,
            controller.signal
          );
        } catch (cause) {
          if (
            !(cause instanceof CheckoutHeadChanged) ||
            !cursor ||
            controller.signal.aborted
          )
            throw cause;
          cursor = null;
          page = await api.checkoutHistory(
            pair,
            checkout.id,
            null,
            controller.signal
          );
        }
        if (!controller.signal.aborted) {
          setHistory((prev) =>
            cursor && prev?.head === page.head
              ? { ...page, commits: [...prev.commits, ...page.commits] }
              : page
          );
        }
      } catch {
        if (!controller.signal.aborted) {
          Logger.warn('coding_agent.checkout_history_failed');
          setError('Could not load commits.');
        }
      } finally {
        if (request.current === controller) {
          request.current = undefined;
          setLoading(false);
          setLoadingMore(false);
        }
      }
    },
    [api, pair, checkout.id]
  );

  const [pickerOpen, setPickerOpen] = useState(false);
  const [branches, setBranches] = useState<CheckoutBranches>();
  const [branchError, setBranchError] = useState<string>();
  const [switchError, setSwitchError] = useState<string>();
  const [switching, setSwitching] = useState(false);
  const branchRequest = useRef<AbortController | undefined>(undefined);
  const subscriptions = useRef<ReturnType<typeof BackHandler.addEventListener> | null>(null);
  const onHardwareBack = useRef(back);
  onHardwareBack.current = back;
  const bindSourceControl = useCallback((view: ComponentRef<typeof View> | null) => {
    subscriptions.current?.remove();
    subscriptions.current = null;
    if (!view) {
      request.current?.abort();
      request.current = undefined;
      branchRequest.current?.abort();
      branchRequest.current = undefined;
    } else if (Platform.OS === 'android') {
      subscriptions.current = BackHandler.addEventListener('hardwareBackPress', () => {
        onHardwareBack.current();
        return true;
      });
    }
  }, []);

  function closeBranches() {
    branchRequest.current?.abort();
    setPickerOpen(false);
  }
  async function openBranches() {
    branchRequest.current?.abort();
    const controller = new AbortController();
    branchRequest.current = controller;
    setSwitchError(undefined);
    setBranchError(undefined);
    setBranches(undefined);
    setPickerOpen(true);
    try {
      const result = await api.checkoutBranches(pair, checkout.id, controller.signal);
      if (!controller.signal.aborted) setBranches(result);
    } catch {
      if (!controller.signal.aborted) {
        Logger.warn('coding_agent.checkout_branches_failed');
        setBranchError('Could not load branches.');
      }
    }
  }
  async function selectBranch(branch: string) {
    if (switchPending.current) return;
    closeBranches();
    if (branch === branches?.current) return;
    const controller = new AbortController();
    branchRequest.current = controller;
    switchPending.current = true;
    setSwitching(true);
    try {
      const moved = await api.switchCheckoutBranch(pair, checkout.id, branch, controller.signal);
      if (!controller.signal.aborted) rememberChanges({ ...moved, comparison: null });
    } catch (cause) {
      if (!controller.signal.aborted) {
        Logger.warn('coding_agent.switch_checkout_branch_failed');
        setSwitchError(cause instanceof Error ? cause.message : 'Could not switch branch.');
      }
    } finally {
      if (!controller.signal.aborted) {
        switchPending.current = false;
        refreshCatalogOnExit.current = true;
        if (exitAfterSwitch.current) {
          onBack(true);
        } else {
          setSwitching(false);
          request.current?.abort();
          request.current = undefined;
          setHistory(undefined);
          if (page === 'changes') void comparison.refetch();
        }
      }
    }
  }
  const cursor =
    history?.head && history.nextOffset !== null
      ? { head: history.head, offset: history.nextOffset }
      : null;
  return (
    <View ref={bindSourceControl} style={hostStyle}>
      <SourceControl
        backLabel={backLabel}
        tab={tab}
        selectTab={next => {
          setPrOpenError(undefined);
          setTab(next);
        }}
        prPanel={{
          result: pullRequest,
          parseReference: parsePullRequestReference,
          link: async number => {
            try {
              await api.linkCheckoutPullRequest(pair, checkout.id, number);
            } catch (cause) {
              Logger.withError(cause).warn('coding_agent.checkout_link_pull_request_failed');
              throw cause;
            }
            await pr.refetch();
          },
          error: prError,
          refresh: () => { setPrOpenError(undefined); void pr.refetch(); },
          open: url => {
            Linking.openURL(url).catch(cause => {
              Logger.withError(cause).warn('coding_agent.checkout_pull_request_open_failed');
              setPrOpenError('Could not open pull request.');
            });
          },
        }}
        openFile={openFile}
        openBranches={() => void openBranches()}
        switchingBranch={switching}
        picker={pickerOpen ? {
          branches: branches?.branches,
          current: branches?.current,
          truncated: branches?.truncated,
          error: branchError,
          retry: () => void openBranches(),
          close: closeBranches,
          select: (name) => void selectBranch(name),
        } : undefined}
        review={
          file && files && fileIndex !== undefined
            ? {
                files,
                index: fileIndex,
                branch: page === 'changes',
                viewed: new Set(
                  files
                    .filter((f) => viewed.has(viewedKey(f.path)))
                    .map((f) => f.path)
                ),
                lines,
                loading: !fileData && !fileError,
                message: fileError
                  ? 'Could not load file diff.'
                  : fileData?.kind === 'binary'
                    ? 'Binary file'
                    : fileData?.kind === 'tooLarge'
                      ? 'File is too large to preview.'
                      : undefined,
                retry: fileError && fileRequest ? () => { void fileQuery.refetch(); } : undefined,
                back,
                select: openFile,
                toggleViewed: () =>
                  mark(file.path, !viewed.has(viewedKey(file.path))),
                advance: () => {
                  if (page === 'changes') mark(file.path, true);
                  openFile((fileIndex + 1) % files.length);
                },
              }
            : undefined
        }
        page={page}
        selected={selected}
        detail={detail}
        comparison={changes?.comparison}
        openHistory={() => {
          setPage('commits');
          if (!history && !request.current) void load(null);
        }}
        openCommit={(commit) => {
          setSelected(commit);
          setPage('detail');
        }}
        head={
          page === 'commits'
            ? (history?.head ?? changes?.head ?? null)
            : (changes?.head ?? null)
        }
        branch={
          page === 'commits' && history
            ? history.branch
            : changes
              ? changes.branch
              : checkout.branch
        }
        commits={history?.commits ?? []}
        loading={page === 'commits' ? loading : busy}
        loadingMore={loadingMore}
        error={page === 'commits' ? error : switchError ?? notice}
        onBack={back}
        onRefresh={() => {
          setSwitchError(undefined);
          if (page === 'commits') void load(null);
          else if (page === 'detail' && selected) void selectedCommit.refetch();
          else if (page === 'changes') void comparison.refetch();
        }}
        onLoadMore={cursor ? () => void load(cursor) : undefined}
      />
    </View>
  );
}

const hostStyle = { flex: 1 };
