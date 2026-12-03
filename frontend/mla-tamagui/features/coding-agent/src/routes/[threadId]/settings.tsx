import { profiledRoute } from '@lib/app-platform';
import { ThreadSettingsOverlay } from '../../ui/ThreadSettingsOverlay';

export default profiledRoute('coding-agent/[threadId]/settings', ThreadSettingsOverlay);
