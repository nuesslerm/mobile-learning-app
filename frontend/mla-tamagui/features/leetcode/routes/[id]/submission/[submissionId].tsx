import { profiledRoute } from '@lib/app-platform';
import { Redirect, useLocalSearchParams } from 'expo-router';

function ProblemSubmissionRoute() {
  const { id } = useLocalSearchParams<{ id: string }>();
  return <Redirect href={{ pathname: '/leetcode/[id]/problem', params: { id } }} />;
}

export default profiledRoute('leetcode/[id]/submission/[submissionId]', ProblemSubmissionRoute);
