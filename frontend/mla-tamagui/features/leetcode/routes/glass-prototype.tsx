import { Redirect } from 'expo-router';

import { profiledRoute } from '@lib/app-platform';

function GlassPrototypeFallback() {
  return <Redirect href="/" />;
}

export default profiledRoute('leetcode/glass-prototype', GlassPrototypeFallback);
