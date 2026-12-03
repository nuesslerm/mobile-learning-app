import { profiledRoute } from '@lib/app-platform';
import { CodeHistoryOverlay } from '../../ui/CodeHistoryOverlay';

export default profiledRoute('leetcode/[id]/history', CodeHistoryOverlay);
