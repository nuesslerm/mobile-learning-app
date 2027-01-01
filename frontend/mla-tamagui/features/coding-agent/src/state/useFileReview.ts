import type { SourceFileReview } from '@lib/skin';
import { useMemo, useState } from 'react';

import type { CheckoutChanges } from '../domain/checkoutHistory';
import { buildMobileDiffLines } from '../domain/diff/mobile-diff-lines';
import { useCheckoutFile } from './sourceControlQueries';
import type { Checkout } from './useCases/sourceControl';

type ChangedFile = NonNullable<CheckoutChanges['comparison']>['files'][number];

/** The files a review goes through, and the two commits each is compared between. */
export type ReviewedFiles = { files: ChangedFile[] | undefined; head: string | null | undefined; base: string | null | undefined; ofBranch: boolean };

const UNREADABLE: Record<string, string> = { binary: 'Binary file', tooLarge: 'File is too large to preview.' };

/** Going through changed files one at a time, with the ones of a branch marked as viewed. */
export function useFileReview(checkout: Checkout, { files, head, base, ofBranch }: ReviewedFiles) {
  const [index, setIndex] = useState<number>();
  const [viewed, setViewed] = useState<ReadonlySet<string>>(new Set());
  const file = index === undefined ? undefined : files?.[index];
  const request = file && head && (!ofBranch || base) ? { head, base: base ?? undefined, path: file.path, oldPath: file.orig_path } : undefined;
  const query = useCheckoutFile(checkout, request);
  const data = query.isFetching ? undefined : query.data;
  const failed = !!file && (!request || query.isError);
  const lines = useMemo(() => (data?.kind === 'text' ? buildMobileDiffLines(data.original ?? '', data.modified ?? '').lines : undefined), [data]);

  const viewedKey = (path: string) => JSON.stringify([head, base, path]);
  function mark(path: string, value: boolean) {
    setViewed((previous) => {
      const next = new Set(previous);
      if (value) next.add(viewedKey(path));
      else next.delete(viewedKey(path));
      return next;
    });
  }
  function reviewOf(current: ChangedFile, among: ChangedFile[], at: number, back: () => void): SourceFileReview {
    return {
      files: among,
      index: at,
      branch: ofBranch,
      viewed: new Set(among.filter((one) => viewed.has(viewedKey(one.path))).map((one) => one.path)),
      lines,
      loading: !data && !failed,
      message: failed ? 'Could not load file diff.' : UNREADABLE[data?.kind ?? ''],
      retry: failed && request ? () => void query.refetch() : undefined,
      back,
      select: setIndex,
      toggleViewed: () => mark(current.path, !viewed.has(viewedKey(current.path))),
      advance: () => {
        if (ofBranch) mark(current.path, true);
        setIndex((at + 1) % among.length);
      },
    };
  }
  return {
    isOpen: index !== undefined,
    open: setIndex as (index: number) => void,
    close: () => setIndex(undefined),
    review: (back: () => void) => (file && files && index !== undefined ? reviewOf(file, files, index, back) : undefined),
  };
}
