import { useCallback, useRef, useState } from 'react';
import { Keyboard } from 'react-native';

import type { ComposerOptionsProps } from '../ports/ChatComponents';
import { useComposerModels } from './state/controlQueries';

export type ComposerOptionsPage = 'Model' | 'Permissions' | 'Effort';

type Presentation = {
  id: symbol;
  visible: boolean;
  opensEffort: boolean;
  loadModels: ComposerOptionsProps['loadModels'];
  page: ComposerOptionsPage;
  busy: boolean;
  error: string;
};

function presentation(visible: boolean, opensEffort: boolean, loadModels: ComposerOptionsProps['loadModels']): Presentation {
  const page: ComposerOptionsPage = visible && opensEffort ? 'Effort' : 'Model';
  return { id: Symbol(), visible, opensEffort, loadModels, page, busy: false, error: '' };
}

export function useComposerOptions(props: ComposerOptionsProps) {
  const { visible, loadModels } = props;
  const opensEffort = Boolean(props.effort);
  const [view, setView] = useState(() => presentation(visible, opensEffort, loadModels));
  if (view.visible !== visible || view.opensEffort !== opensEffort || view.loadModels !== loadModels) {
    setView(presentation(visible, opensEffort, loadModels));
  }

  const operation = useRef<{ viewId: symbol; request: symbol } | undefined>(undefined);
  const sheetRef = useCallback((surface: unknown) => {
    if (surface) Keyboard.dismiss();
  }, []);
  const { page, busy } = view;
  const models = useComposerModels(loadModels, visible && page === 'Model');
  const error = view.error || (page === 'Model' && models.isError && !models.isFetching ? 'Could not load models.' : '');
  function setPage(next: ComposerOptionsPage) {
    setView((current) => ({ ...current, page: next, error: '' }));
  }
  function returnToModels() {
    setPage('Model');
  }
  function select(slug: string) {
    if (operation.current?.viewId === view.id) return;
    const save = page === 'Effort' ? props.effort?.select : page === 'Model' ? props.setModel : props.setPermission;
    if (!save) return;

    const request = Symbol();
    operation.current = { viewId: view.id, request };
    setView((current) => ({ ...current, busy: true, error: '' }));
    void save(slug).then(
      () => {
        if (operation.current?.request !== request) return;
        operation.current = undefined;
        setView((current) => current.id === view.id ? { ...current, page: 'Model', busy: false } : current);
      },
      () => {
        if (operation.current?.request !== request) return;
        operation.current = undefined;
        setView((current) => current.id === view.id ? { ...current, busy: false, error: 'Could not save this choice.' } : current);
      }
    );
  }
  const modelName = models.data?.find((item) => item.slug === props.selectedModel)?.name;
  return {
    page,
    setPage,
    sheetRef,
    error,
    busy,
    load: () => void models.refetch(),
    returnToModels,
    select,
    permission: props.permissions.find((item) => item.slug === props.permission),
    label: props.selectedModel && props.selectedModel !== 'default' ? (modelName ?? props.selectedModel) : 'Model',
    choices: page === 'Effort' ? props.effort?.choices : page === 'Permissions' ? props.permissions : models.data,
    selected: page === 'Effort' ? props.effort?.current : page === 'Permissions' ? props.permission : props.selectedModel,
  };
}
