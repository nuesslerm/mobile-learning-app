import { profiledRoute } from '@lib/app-platform';
import { LeetCodeLiveContainer } from '../di/LeetCodeContainer';
import { LeetCodeFixtureOverrides } from '../di/fixtureOverrides';
import { LibraryHomeScreen } from '../ui/library/LibraryHomeScreen';

function AlgorithmsLibraryRoute() {
  return (
    <LeetCodeFixtureOverrides>
      <LeetCodeLiveContainer>
        <LibraryHomeScreen />
      </LeetCodeLiveContainer>
    </LeetCodeFixtureOverrides>
  );
}

export default profiledRoute('leetcode/library', AlgorithmsLibraryRoute);
