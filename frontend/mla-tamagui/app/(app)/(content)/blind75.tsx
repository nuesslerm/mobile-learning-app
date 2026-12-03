import { profiledRoute } from '@lib/app-platform';
import { ProblemListScreen } from '@/features/leetcode';

function HomeScreen() {
  return <ProblemListScreen />;
}

export default profiledRoute('shell/blind75', HomeScreen);
