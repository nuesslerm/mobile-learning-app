import { profiledRoute } from '@lib/app-platform';
import { ProblemDescriptionOverlay } from '../../ui/ProblemDescriptionOverlay';

export default profiledRoute('leetcode/[id]/description', ProblemDescriptionOverlay);
