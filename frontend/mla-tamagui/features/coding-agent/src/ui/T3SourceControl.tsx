import { RcaUnavailable, WorktreeMissing } from '../domain/t3Mobile';
import { BackHandler, Linking, Platform, View } from 'react-native';
import { type SourceCommit } from '@lib/skin';
import { SourceControl } from '@lib/skin/ui';
import { Logger } from '@lib/logging';
import { useCallback, useRef, useState, type ComponentRef } from 'react';
import { parsePullRequestReference, type CheckoutChanges, type CheckoutCommit, type CheckoutHistory } from '../domain/checkoutHistory';
import type { Pairing } from '../domain/mobile';
import type { CheckoutRow } from '../domain/workspaceCatalog';
import { useCheckoutChanges, useCheckoutCommit, useCheckoutPullRequest } from '../state/sourceControlQueries';
import { useBranchPicker } from '../state/useBranchPicker';
import { useCheckoutHistory } from '../state/useCheckoutHistory';
import { useCodingAgent } from '../state/useCases';
import type { Checkout } from '../state/useCases/sourceControl';
import { useFileReview, type ReviewedFiles } from '../state/useFileReview';

type SourceControlProps = {
  pair: Pairing;
  checkout: CheckoutRow;
  backLabel?: string;
  onBack: (branchMayHaveChanged: boolean) => void;
};

export function T3SourceControl(props: SourceControlProps) {
  return <CheckoutSourceControl key={props.checkout.id} {...props} />;
}

function usePullRequestPanel(target: Checkout, shown: boolean) {
  const { run } = useCodingAgent();
  const query = useCheckoutPullRequest(target, shown);
  const [openError, setOpenError] = useState<string>();
  const clearOpenError = () => setOpenError(undefined);
  return {
    clearOpenError,
    panel: {
      result: query.isFetching ? undefined : query.data,
      parseReference: parsePullRequestReference,
      link: async (number: number) => {
        try {
          await run({ kind: 'LinkPullRequest', ...target, number });
        } catch (cause) {
          Logger.withError(cause).warn('coding_agent.checkout_link_pull_request_failed');
          throw cause;
        }
        await query.refetch();
      },
      error: openError ?? (query.isError ? 'Could not load pull request.' : undefined),
      refresh: () => { clearOpenError(); void query.refetch(); },
      open: (url: string) => {
        Linking.openURL(url).catch(cause => {
          Logger.withError(cause).warn('coding_agent.checkout_pull_request_open_failed');
          setOpenError('Could not open pull request.');
        });
      },
    },
  };
}

/** Runs `onBack` for Android's back button while the bound view is up. */
function useHardwareBack(onBack: () => void) {
  const subscription = useRef<ReturnType<typeof BackHandler.addEventListener> | null>(null);
  const latestBack = useRef(onBack);
  latestBack.current = onBack;
  return useCallback((view: ComponentRef<typeof View> | null) => {
    subscription.current?.remove();
    subscription.current = null;
    if (!view || Platform.OS !== 'android') return;
    subscription.current = BackHandler.addEventListener('hardwareBackPress', () => {
      latestBack.current();
      return true;
    });
  }, []);
}

function noticeOf(cause: Error | null): string | undefined {
  if (!cause) return undefined;
  return cause instanceof WorktreeMissing || cause instanceof RcaUnavailable ? cause.message : 'Could not load changes.';
}

type Page = 'changes' | 'commits' | 'detail';

function reviewedFiles(page: Page, changes: CheckoutChanges | undefined, commit: SourceCommit | undefined, detail: CheckoutCommit | undefined): ReviewedFiles {
  if (page === 'detail') return { files: detail?.files, head: commit?.sha, base: commit?.parent, ofBranch: false };
  return { files: changes?.comparison?.files, head: changes?.head, base: changes?.comparison?.baseOid, ofBranch: page === 'changes' };
}

/** The branch and head the screen names. The commits are read apart from the changes, so on their page they are the ones to go by. */
function namedCheckout(checkout: CheckoutRow, changes: CheckoutChanges | undefined, history: CheckoutHistory | undefined) {
  const known = changes ?? { head: null, branch: checkout.branch };
  return { head: history?.head ?? known.head ?? null, branch: history ? history.branch : known.branch };
}

function CheckoutSourceControl({ pair, checkout, backLabel, onBack }: SourceControlProps) {
  const [page, setPage] = useState<Page>('changes');
  const [tab, setTab] = useState<'changes' | 'pr'>('changes');
  const [selected, setSelected] = useState<SourceCommit>();
  const target = { pair, checkoutId: checkout.id };
  const pullRequest = usePullRequestPanel(target, tab === 'pr');
  const { result: comparison, remember: rememberChanges } = useCheckoutChanges(target, page === 'changes');
  const selectedCommit = useCheckoutCommit(target, page === 'detail' ? selected?.sha : undefined);
  const changes = comparison.data;
  const detail = selectedCommit.isFetching ? undefined : selectedCommit.data;
  const read = page === 'detail' ? selectedCommit : comparison;
  const files = useFileReview(target, reviewedFiles(page, changes, selected, detail));
  const commits = useCheckoutHistory(target);
  const branches = useBranchPicker(target, {
    onMoved: rememberChanges,
    onSettled: () => {
      commits.forget();
      if (page === 'changes') void comparison.refetch();
    },
    onLeave: onBack,
  });
  const back = () => {
    if (files.isOpen) files.close();
    else if (page === 'detail') setPage('commits');
    else if (page === 'commits') setPage('changes');
    else branches.leave();
  };
  const bindHost = useHardwareBack(back);
  const status = page === 'commits'
    ? { ...namedCheckout(checkout, changes, commits.history), loading: commits.loading, error: commits.error }
    : { ...namedCheckout(checkout, changes, undefined), loading: read.isFetching || read.isPending, error: branches.switchError ?? noticeOf(read.error) };
  return (
    <View ref={bindHost} style={hostStyle}>
      <SourceControl
        {...status}
        backLabel={backLabel}
        tab={tab}
        selectTab={next => {
          pullRequest.clearOpenError();
          setTab(next);
        }}
        prPanel={pullRequest.panel}
        openFile={files.open}
        openBranches={branches.show}
        switchingBranch={branches.switching}
        picker={branches.picker}
        review={files.review(back)}
        page={page}
        selected={selected}
        detail={detail}
        comparison={changes?.comparison}
        openHistory={() => {
          setPage('commits');
          commits.open();
        }}
        openCommit={(commit) => {
          setSelected(commit);
          setPage('detail');
        }}
        commits={commits.history?.commits ?? []}
        loadingMore={commits.loadingMore}
        onBack={back}
        onRefresh={() => {
          branches.clearSwitchError();
          if (page === 'commits') commits.reload();
          else if (page === 'detail' && selected) void selectedCommit.refetch();
          else if (page === 'changes') void comparison.refetch();
        }}
        onLoadMore={commits.loadMore}
      />
    </View>
  );
}

const hostStyle = { flex: 1 };
