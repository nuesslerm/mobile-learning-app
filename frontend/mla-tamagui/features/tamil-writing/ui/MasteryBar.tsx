import { useSkin } from '@lib/skin';

export type MasteryBarProps = {
  /** 0..1. Values outside the range are clamped rather than overflowing. */
  ratio: number;
  testID: string;
};

/** How much of a lesson or a course is mastered. */
export function MasteryBar({ ratio, testID }: MasteryBarProps): React.ReactElement {
  const skin = useSkin();
  return <skin.ProgressBar ratio={ratio} testID={testID} />;
}
