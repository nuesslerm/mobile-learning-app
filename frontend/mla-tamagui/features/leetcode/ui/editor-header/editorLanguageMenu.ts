import type { HeaderMenuSpec } from '@lib/skin';

export type EditorLanguage = 'python3' | 'javascript';

export const EDITOR_LANGUAGES: readonly EditorLanguage[] = ['python3', 'javascript'];

const languages: readonly { label: string; language?: EditorLanguage }[] = [
  { label: 'C++' },
  { label: 'Java' },
  { label: 'Python3', language: 'python3' },
  { label: 'Python' },
  { label: 'JavaScript', language: 'javascript' },
  { label: 'TypeScript' },
  { label: 'C#' },
  { label: 'C' },
  { label: 'Go' },
  { label: 'Kotlin' },
  { label: 'Swift' },
  { label: 'Rust' },
  { label: 'Ruby' },
  { label: 'PHP' },
  { label: 'Dart' },
  { label: 'Scala' },
  { label: 'Elixir' },
  { label: 'Erlang' },
  { label: 'Racket' },
];

export function editorLanguageMenu(
  selected: EditorLanguage,
  available: readonly EditorLanguage[],
  onChange: (language: EditorLanguage) => void,
  onUnavailable: (label: string) => void
): HeaderMenuSpec {
  return {
    testID: 'ProblemEditorLanguagePicker-Trigger',
    accessibilityLabel: 'Language',
    icon: 'code',
    label: languages.find(({ language }) => language === selected)?.label,
    items: languages.map(({ label, language }) => {
      const enabled = language !== undefined && available.includes(language);
      return {
        testID: language
          ? `ProblemEditorLanguagePicker-${language === 'python3' ? 'Python' : label}`
          : `ProblemEditorLanguageUnavailable-${label}`,
        label,
        checked: enabled ? language === selected : undefined,
        disabled: language !== undefined && !enabled,
        onPress: () => {
          if (!enabled) onUnavailable(label);
          else if (language !== selected) onChange(language);
        },
      };
    }),
  };
}
