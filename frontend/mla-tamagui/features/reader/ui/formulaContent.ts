export type FormulaContent = {
  expression: string;
  fallback: string;
  symbols?: readonly { expression: string; meaning: string; label: string }[];
  compact?: boolean;
  termsOnly?: boolean;
  onMeasured?: () => void;
};
