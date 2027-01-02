import { openAgent } from '@feature/coding-agent/AgentDock';
import { DependencyOverridesProvider } from '@lib/app-di';
import { profiledRoute } from '@lib/app-platform';
import ReaderRoute from '@/features/reader/routes/reader';

const integration = { readerChat: { chat: openAgent } };
function FullReader() {
  return (
    <DependencyOverridesProvider overrides={integration}>
      <ReaderRoute />
    </DependencyOverridesProvider>
  );
}

export default profiledRoute('shell/reader', FullReader);
