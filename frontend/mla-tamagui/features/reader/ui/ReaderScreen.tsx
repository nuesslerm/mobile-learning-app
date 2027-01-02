import { useReader } from '../state/useCases';
import { useJournal } from '../state/useJournal';
import { Workspace } from './Workspace';

export function ReaderScreen() {
  const { chat } = useReader();
  const session = useJournal();
  return <Workspace key={session.answer ? 'problem' : 'start'} session={session} chat={chat} />;
}
