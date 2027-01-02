import type { Demo } from '../domain/ports';
import type { Approach } from '../domain/answer';

const pairs: Approach = {
  id: 'pairs',
  title: 'Check every distinct pair',
  code: [
    {
      step: 'pairs',
      note: 'Starting j after i rules out using one index twice.',
      lines: [
        'def two_sum(nums, target):',
        '  for i in range(len(nums)):',
        '    # Only check later positions.',
        '    for j in range(i + 1, len(nums)):',
        '      if nums[i] + nums[j] == target:',
        '        return [i, j]',
        '  return []',
      ],
      highlighted: [3, 4, 5],
      pseudo: [
        'ALGORITHM TwoSum(nums, target):',
        '  FOR i <- 0 TO LENGTH(nums) - 1 DO',
        '    FOR j <- i + 1 TO LENGTH(nums) - 1 DO',
        '      IF nums[i] + nums[j] == target THEN',
        '        RETURN [i, j]',
        '      END IF',
        '    END FOR',
        '  END FOR',
        '  RETURN []',
        'END ALGORITHM',
      ],
      pseudoHighlights: [2, 3, 4],
    },
  ],
  focusSteps: ['pairs'],
  explanation: {
    answer: 'Pick a number, then check every number to its right for the missing amount.',
    examples: ['[3, 2, 4]   target 6', '2 + 4 = 6   →   indices [1, 2]'],
    takeaway: 'The single 3 cannot pair with itself.',
    walkthrough: ['Skip 3 + 2 and 3 + 4. Neither makes 6.', 'Move to index 1. Its partner is at index 2.'],
    cost: 'For n numbers, at most n(n − 1)/2 checks. O(n²) time and O(1) extra space.',
  },
};

const lookup: Approach = {
  id: 'lookup',
  title: 'Remember each earlier index',
  code: [
    {
      step: 'lookup',
      note: 'Look up the missing value before storing the current index.',
      lines: [
        'def two_sum(nums, target):',
        '  seen = {}',
        '  for i, value in enumerate(nums):',
        '    # Have we seen its partner?',
        '    need = target - value',
        '    if need in seen:',
        '      return [seen[need], i]',
        '    seen[value] = i',
        '  return []',
      ],
      highlighted: [4, 5, 6, 7],
      pseudo: [
        'ALGORITHM TwoSum(nums, target):',
        '  seen <- EMPTY MAP',
        '  FOR EACH (i, value) IN ENUMERATE(nums) DO',
        '    need <- target - value',
        '    IF need IN seen THEN',
        '      RETURN [seen[need], i]',
        '    END IF',
        '    seen[value] <- i',
        '  END FOR',
        '  RETURN []',
        'END ALGORITHM',
      ],
      pseudoHighlights: [3, 4, 5, 7],
    },
  ],
  focusSteps: ['lookup'],
  explanation: {
    answer: 'Store each value with its index. Check for the missing partner in one lookup.',
    examples: ['[3, 2, 4]   target 6', '4 needs 2   →   already at index 1'],
    takeaway: 'Looking up the partner before inserting prevents a number from matching itself.',
    walkthrough: ['Remember 3 at index 0 and 2 at index 1.', 'At index 2, return [1, 2].'],
    cost: 'For n numbers, O(n) expected time and O(n) extra space.',
  },
};

export const twoSum: Demo = {
  title: 'Two Sum',
  evidence: 'Find two distinct indices in [3, 2, 4] whose values add up to 6. Return the indices, not the values.',
  prompts: ['Can I use the same number twice?', 'What if no pair adds up to the target?'],
  source: {
    prompt: 'Two Sum',
    start(publish) {
      publish({
        question:
          'Return the indices of two different positions whose values add up to the target. Return an empty list if no pair exists.',
        title: pairs.title,
        code: pairs.code,
      });
      const description = setTimeout(() => publish({ explanation: pairs.explanation }), 520);
      const choices = setTimeout(() => publish({ alternatives: [lookup] }), 660);
      return () => {
        clearTimeout(description);
        clearTimeout(choices);
      };
    },
  },
  followup(turn, missing) {
    const approach = turn.code?.[0]?.step === 'lookup' ? lookup : pairs;
    return {
      question: twoSum.prompts[missing ? 1 : 0],
      code: approach.code.map((section) =>
        missing
          ? {
              ...section,
              highlighted: [section.lines.length - 1],
              pseudoHighlights: [(section.pseudo?.length ?? 2) - 2],
            }
          : section
      ),
      focusSteps: approach.focusSteps,
      explanation: {
        ...approach.explanation,
        answer: missing
          ? 'The search finishes without a match and returns an empty list.'
          : 'Yes, if the value occurs at two different indices.',
        examples: missing
          ? ['[3, 2, 4]   target 10   →   []']
          : ['[3, 3]   target 6   →   [0, 1]', '[3]   target 6   →   []'],
        takeaway: missing
          ? 'The final return belongs outside the loop.'
          : 'Values may repeat. Indices must be distinct.',
        walkthrough: [
          missing
            ? 'Even the largest pair, 3 + 4, falls short of 10.'
            : approach === pairs
              ? 'The second loop starts at i + 1.'
              : 'Only earlier positions are in the map.',
        ],
      },
    };
  },
};
