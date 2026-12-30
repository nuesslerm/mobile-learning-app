use super::heading;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Check {
    #[default]
    Unknown,
    Matched,
    Contradicted,
}

fn numbers(value: &str) -> Option<Vec<i64>> {
    let list = value.trim_start().strip_prefix('[')?.split_once(']')?.0;
    if list.trim().is_empty() {
        return Some(Vec::new());
    }
    list.split(',').map(|s| s.trim().parse().ok()).collect()
}

fn step_valid(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).filter(|(l, r)| l != r).count() == 1
}

fn chains(question: &str, example: &str) -> bool {
    let Some((_, input)) = question.split_once("given ") else {
        return true;
    };
    let mut words = input
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|s| !s.is_empty());
    let Some(start) = words.next() else {
        return true;
    };
    let Some(end) = words
        .next()
        .filter(|s| s.len() == start.len() && *s != start)
    else {
        return true;
    };
    let mut length = None;
    for field in example.split(['\n', '|', ']']) {
        let Some(i) = field.find(start) else { continue };
        let path = &field[i..];
        if !(path.contains('→')
            || path.contains("->")
            || path.contains("\",")
            || path.contains("',"))
        {
            continue;
        }
        let sequence: Vec<_> = path
            .split(|c: char| !c.is_ascii_alphabetic())
            .filter(|s| !s.is_empty())
            .collect();
        if sequence.len() < 3 || sequence.first() != Some(&start) || sequence.last() != Some(&end) {
            continue;
        }
        if !sequence.windows(2).all(|p| step_valid(p[0], p[1]))
            || length.is_some_and(|n| n != sequence.len())
        {
            return false;
        }
        length = Some(sequence.len());
    }
    true
}

fn index_pairs(text: &str, trace: &str) -> Option<Check> {
    let claim = heading(text, "Answer")?.to_lowercase();
    if !(claim.contains("i < j")
        && claim.contains("sum")
        && (claim.contains("indices") || claim.contains("index pair") || claim.contains("(i, j)")))
        || claim.contains("one-based")
        || claim.contains("1-based")
    {
        return None;
    }
    let (input, output) = trace.split_once("output:")?;
    let (_, input) = input.split_once("input:")?;
    let list = numbers(input.get(input.find('[')?..)?)?;
    if list.len() > 128 {
        return None;
    }
    let target = input
        .split_once("target")?
        .1
        .trim_start_matches([' ', ':', '='])
        .split(|c: char| !c.is_ascii_digit() && c != '-')
        .next()?
        .parse::<i64>()
        .ok()?;
    let normalized = output
        .trim_start()
        .trim_start_matches("text")
        .trim_start()
        .replace('(', "[")
        .replace(')', "]");
    let pairs = serde_json::Deserializer::from_str(&normalized)
        .into_iter::<Vec<[usize; 2]>>()
        .next()?
        .ok()?;
    if pairs
        .iter()
        .any(|&[i, j]| i >= j || j >= list.len() || list[i].checked_add(list[j]) != Some(target))
    {
        return Some(Check::Contradicted);
    }
    if !claim.contains("every pair")
        && !claim.contains("all index pairs")
        && !claim.contains("all unordered index pairs")
    {
        return None;
    }
    let expected = (0..list.len())
        .flat_map(|i| (i + 1..list.len()).map(move |j| [i, j]))
        .filter(|&[i, j]| list[i].checked_add(list[j]) == Some(target))
        .count();
    let unique = pairs.iter().collect::<std::collections::BTreeSet<_>>();
    Some(if pairs.len() == expected && unique.len() == expected {
        Check::Matched
    } else {
        Check::Contradicted
    })
}

pub fn check(text: &str) -> Check {
    let (Some(task), Some(trace)) = (heading(text, "Question"), heading(text, "Example")) else {
        return Check::Unknown;
    };
    let task = task.to_lowercase().replace('`', "");
    let trace = trace.to_lowercase().replace('`', "");
    if (task.contains("one letter") || task.contains("one-letter"))
        && task.contains("shortest")
        && !chains(&task, &trace)
    {
        return Check::Contradicted;
    }
    if let Some(result) = index_pairs(text, &trace) {
        return result;
    }
    let Some((given, expected)) = task.split_once("expected:") else {
        return Check::Unknown;
    };
    let Some((input, output)) = trace.split_once("output:") else {
        return Check::Unknown;
    };
    let Some((_, example_input)) = given.split_once("input:") else {
        return Check::Unknown;
    };
    let normalize = |s: &str| {
        s.trim()
            .trim_end_matches(['.', ','])
            .split_whitespace()
            .collect::<String>()
    };
    if normalize(input.trim_start_matches("input:")) != normalize(example_input) {
        return Check::Unknown;
    }
    match (numbers(expected), numbers(output)) {
        (Some(a), Some(b)) if a == b => Check::Matched,
        (Some(_), Some(_)) => Check::Contradicted,
        _ => Check::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn given_index_constraints_when_a_pair_is_reversed_missing_or_wrong_then_reject_the_trace() {
        let prompt="## Question\nPairs\n## Answer\nEvery pair of indices i < j whose sum equals the target.\n## Example\nInput: [2,3,2], target 5\nOutput: ";
        assert_eq!(check(&format!("{prompt}[(0,1),(1,2)]")), Check::Matched);
        for pairs in ["[(0,1),(2,1)]", "[[0,1]]", "[[0,2],[0,1]]", "[(2,3)]"] {
            assert_eq!(check(&format!("{prompt}{pairs}")), Check::Contradicted);
        }
    }

    #[test]
    fn given_a_known_result_when_the_example_changes_inputs_then_it_stays_unknown() {
        let clean="## Question\nInput: [2,3], goal=5. Expected: [0,1]\n## Example\nInput: [2, 3], goal=5\nOutput: [0, 1]";
        assert_eq!(check(clean), Check::Matched);
        assert_eq!(
            check(&clean.replace("Output: [0, 1]", "Output: []")),
            Check::Contradicted
        );
        assert_eq!(check(&clean.replace("[2, 3]", "[3, 5]")), Check::Unknown);
    }
    #[test]
    fn given_shortest_one_letter_paths_when_a_step_or_tie_is_impossible_then_flag_only_the_example()
    {
        let draft="## Question\nGiven cat, dog and cat, cot, cog, dog return all shortest paths changing one letter each step\n## Example\ncat → cot → cog → dog";
        assert_eq!(check(draft), Check::Unknown);
        assert_eq!(check(&draft.replace("cot → ", "")), Check::Contradicted);
        assert_eq!(
            check(&format!("{draft}\ncat → bat → bot → bog → dog")),
            Check::Contradicted
        );
        assert_eq!(
            check(&draft.replace("cat → cot → cog → dog", r#"[["cat","cog","dog"]]"#)),
            Check::Contradicted
        );
    }
}
