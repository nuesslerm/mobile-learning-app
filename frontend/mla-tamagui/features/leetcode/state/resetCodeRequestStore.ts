import { createOverlayRequestStore } from '@lib/navigation';

export type ResetCodeRequest = {
  problemId: string;
  onConfirm: () => void;
  onCancel: () => void;
};

export const useResetCodeRequestStore =
  createOverlayRequestStore<ResetCodeRequest>('leetcode.resetCode');
