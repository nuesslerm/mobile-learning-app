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

// A small literal dictionary lets us check path count without executing the supplied solution.
fn dictionary<'a>(input: &'a str, start: &'a str, end: &str) -> Option<Vec<&'a str>> {
    let (given, _) = input.split_once("return all shortest")?;
    let (ends, entries) = given.split_once(" and ")?;
    if ends.trim() != format!("{start}, {end}") || start.len() > 32 {
        return None;
    }
    let mut words = vec![start];
    for word in entries
        .trim()
        .trim_end_matches([',', '.'])
        .split(',')
        .map(str::trim)
    {
        if word.len() != start.len() || !word.bytes().all(|b| b.is_ascii_alphabetic()) {
            return None;
        }
        if !words.contains(&word) {
            words.push(word);
        }
        if words.len() > 64 {
            return None;
        }
    }
    words.contains(&end).then_some(words)
}

struct Paths {
    distances: Vec<usize>,
    end: usize,
    count: usize,
}

fn shortest(words: &[&str], end: &str) -> Option<Paths> {
    let mut queue = std::collections::VecDeque::from([0]);
    let mut distances = vec![usize::MAX; words.len()];
    let mut counts = vec![0usize; words.len()];
    distances[0] = 1;
    counts[0] = 1;
    while let Some(i) = queue.pop_front() {
        if words[i] == end {
            return Some(Paths {
                distances,
                end: i,
                count: counts[i],
            });
        }
        for (j, other) in words.iter().enumerate() {
            if !step_valid(words[i], other) {
                continue;
            }
            if distances[j] == usize::MAX {
                distances[j] = distances[i] + 1;
                queue.push_back(j);
            }
            if distances[j] == distances[i] + 1 {
                counts[j] = counts[j].saturating_add(counts[i]);
            }
        }
    }
    None
}

fn endpoints(question: &str) -> Option<(&str, &str, &str)> {
    let (_, input) = question.split_once("given ")?;
    let mut words = input
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|s| !s.is_empty());
    let start = words.next()?;
    let end = words
        .next()
        .filter(|s| s.len() == start.len() && *s != start)?;
    Some((input, start, end))
}

// A correct addition can still choose the wrong discount. Only repair self-contained illustrations.
struct Fares {
    cities: Vec<u32>,
    prices: Vec<u32>,
    paid: Vec<Option<u32>>,
}

fn fares(route: &str) -> Option<Fares> {
    let mut segments = math_body(route)?.split(r"\xrightarrow{");
    let start = segments.next()?.trim().parse::<u32>().ok()?;
    let mut result = Fares { cities: vec![start], prices: vec![], paid: vec![] };
    for segment in segments {
        let (price, end) = segment.split_once('}')?;
        let (full, paid) = match price.split_once(r"\to") {
            Some((x, y)) => (x.trim(), Some(y.trim().parse::<u32>().ok()?)),
            None => (price, None),
        };
        let full = full.parse::<u32>().ok()?;
        let end = end.trim().parse::<u32>().ok()?;
        if full == 0 || result.cities.contains(&end) || result.prices.len() >= 16 {
            return None;
        }
        result.cities.push(end);
        result.prices.push(full);
        result.paid.push(paid);
    }
    (result.prices.len() >= 2).then_some(result)
}

fn labelled_route(example: &str) -> Option<String> {
    let mut lines = example.lines().map(str::trim).filter(|line| !line.is_empty());
    let original = fares(lines.next()?.strip_prefix("Original route: ")?)?;
    let discount = math_body(lines.next()?.strip_prefix("Discounted flight price: ")?)?;
    let paid = math_body(lines.next()?.strip_prefix("Paid route: ")?)?;
    let (path, total) = paid.split_once('=')?;
    let [start, via, end] = <[u32; 3]>::try_from(original.cities).ok()?;
    let [a, b] = <[u32; 2]>::try_from(original.prices).ok()?;
    if original.paid != [None; 2] || lines.next().is_some() {
        return None;
    }
    let compact = |text: &str| text.split_whitespace().collect::<String>();
    for (price, left, right) in [(a, a / 2, b), (b, a, b / 2)] {
        let saving = price - price / 2;
        if compact(discount) != format!(r"{price}\xrightarrow{{{saving}}}{}", price / 2)
            || compact(path) != format!(r"{start}\xrightarrow{{{left}}}{via}\xrightarrow{{{right}}}{end}")
            || total.trim().parse::<u32>().ok()? != left.checked_add(right)?
        {
            continue;
        }
        let arrow = |full, cost| {
            if full == cost { format!("{full}") } else { format!(r"{full}\to{cost}") }
        };
        return Some(format!(
            "Illustration: \\({start} \\xrightarrow{{{}}} {via} \\xrightarrow{{{}}} {end}\\)\n\\({left} + {right} = {total}\\)",
            arrow(a, left), arrow(b, right)
        ));
    }
    None
}

// A before/after pair can arrive as one path with the starting city omitted on the second copy.
fn joined_route(example: &str) -> Option<String> {
    let (path, total) = math_body(example)?.split_once(r"\Rightarrow")?;
    let arrow = r"\xrightarrow{";
    let (split, _) = path.match_indices(arrow).nth(2)?;
    let before = fares(&format!("$ {} $", &path[..split]))?;
    let route = format!("$ {} {} $", before.cities[0], &path[split..]);
    let after = fares(&route)?;
    if before.cities != after.cities || before.prices != after.prices
        || before.paid != [None; 2] || after.paid == [None; 2]
    {
        return None;
    }
    Some(format!("Illustration: {route}\n$ {total} $"))
}

fn discounted_leg(prices: &[u32], paid: &[Option<u32>], expr: &str) -> Option<usize> {
    let terms = expr.split('+').collect::<Vec<_>>();
    if terms.len() != prices.len() {
        return None;
    }
    let mut selected = None;
    for (i, &price) in prices.iter().enumerate() {
        let term = terms[i];
        if paid[i].is_none() && term == price.to_string() {
            continue;
        }
        if selected.is_some() || paid[i].is_some_and(|cost| cost != price / 2)
            || !(term == format!(r"\lfloor{price}/2\rfloor")
                || term == format!(r"\lfloor\frac{{{price}}}{{2}}\rfloor")
                || term == format!("⌊{price}/2⌋")
                || paid[i].is_some_and(|cost| term == cost.to_string()))
        {
            return None;
        }
        selected = Some(i);
    }
    selected
}

fn paid_equation<'a>(
    cities: &[u32],
    prices: &[u32],
    paid: &mut [Option<u32>],
    mut lines: impl Iterator<Item = &'a str>,
) -> Option<(String, bool)> {
    let mut wrong_start = false;
    let mut equation = lines.next()?;
    let (path, total) = equation.split_once(", total ").unzip();
    if let Some(after) = fares(path.unwrap_or(equation)) {
        if paid.iter().chain(&after.paid).any(Option::is_some) || after.cities[1..] != cities[1..] {
            return None;
        }
        // A model sometimes copies the first fare into the origin of the paid diagram.
        wrong_start = after.cities[0] != cities[0];
        if wrong_start && (after.cities[0] != prices[0] || total.is_none()) {
            return None;
        }
        for (i, price) in prices.iter().enumerate() {
            if after.prices[i] != *price {
                paid[i] = Some(after.prices[i]);
            }
        }
        if paid.iter().all(Option::is_none) || (wrong_start && paid[0].is_none()) {
            return None;
        }
        equation = match total {
            Some(value) => value.trim_end_matches('.'),
            None => lines.next()?,
        };
    }
    let equation = std::iter::once(equation).chain(lines).flat_map(str::split_whitespace)
        .collect::<String>().replace(r"\left", "").replace(r"\right", "");
    Some((equation, wrong_start))
}

fn half_price(question: &str, example: &str) -> Option<(Check, String)> {
    if !question.contains("coupon")
        || !question.contains("halve")
        || !question.contains("any single")
        || !(question.contains("rounded down") || question.contains("⌊x/2⌋"))
        || !(question.contains("cheapest") || question.contains("minimum-price"))
    {
        return None;
    }
    let joined = joined_route(example);
    let normalized = labelled_route(example);
    let example = joined.as_deref().or(normalized.as_deref()).unwrap_or(example);
    let mut lines = example.lines().map(str::trim).filter(|line| !line.is_empty());
    let label = lines.next()?;
    let route = if matches!(label, "### Illustration" | "**Illustration**" | "Illustration:") {
        lines.next()?
    } else {
        label.strip_prefix("Illustration:")?.trim()
    };
    let Fares { cities, prices, mut paid } = fares(route)?;
    let (equation, wrong_start) = paid_equation(&cities, &prices, &mut paid, lines)?;
    let (expr, value) = math_body(&equation)?.split_once('=')?;
    let selected = discounted_leg(&prices, &paid, expr)?;
    let saving = |i: usize| prices[i].div_ceil(2);
    let best = (0..prices.len()).max_by_key(|&i| saving(i))?;
    let mut costs = prices.clone();
    costs[best] /= 2;
    let amount = costs.iter().try_fold(0u32, |sum, &cost| sum.checked_add(cost))?;
    let value = value.parse::<u32>().ok()?;
    if wrong_start && value != amount.checked_add(saving(best) - saving(selected))? {
        return None;
    }
    let matches = value == amount && saving(selected) == saving(best);
    if joined.is_some() && !matches {
        return None;
    }
    let status = if matches && joined.is_none() && !wrong_start {
        Check::Matched
    } else {
        Check::Contradicted
    };
    let mut sum = costs.iter().map(u32::to_string).collect::<Vec<_>>();
    if paid.iter().all(Option::is_none) {
        sum[best] = format!(r"\lfloor {}/2 \rfloor", prices[best]);
        let sum = sum.join(" + ");
        return Some((status, format!("## Example\n### Illustration\n{route}\n\n${sum} = {amount}$")));
    }
    let mut path = cities[0].to_string();
    for (i, price) in prices.iter().enumerate() {
        let label = if i == best { format!(r"{price}\to{}", costs[i]) } else { price.to_string() };
        path.push_str(&format!(r" \xrightarrow{{{label}}} {}", cities[i + 1]));
    }
    let sum = sum.join(" + ");
    Some((status, format!("## Example\nIllustration:\n\\({path}\\)\n\n\\[\n{sum} = {amount}\n\\]")))
}

fn math_body(text: &str) -> Option<&str> {
    [("$$", "$$"), ("$", "$"), (r"\(", r"\)"), (r"\[", r"\]")]
        .into_iter()
        .find_map(|(open, close)| text.strip_prefix(open)?.strip_suffix(close))
}

// Drop a generated objection only when the sample itself contains a route at the stated price.
fn verified_sample<'a>(sources: &'a str, trace: &str) -> Option<&'a str> {
    let (facts, claim) = sources.rsplit_once("\n**Assumption:**")?;
    if claim.contains('\n') || !claim.contains("example") || !claim.ends_with("inconsistent.") {
        return None;
    }
    let route = fares(trace.lines().next()?.strip_prefix("Original route: ")?)?;
    let [start, via, end] = <[u32; 3]>::try_from(route.cities).ok()?;
    let [a, b] = <[u32; 2]>::try_from(route.prices).ok()?;
    let amount = (a / 2).checked_add(b)?.min(a.checked_add(b / 2)?);
    let claimed = claim.split_once(r"minimum is \(")?.1.split_once(r"\)")?.0;
    if claimed.parse::<u32>().ok()? <= amount || !claim.contains(&format!(r"output \({amount}\)")) {
        return None;
    }
    let (input, output) = facts.rsplit_once("Input:\n")?.1.split_once("\nOutput:\n")?;
    let mut rows = input.lines().skip(1);
    let (cities, _) = rows.next()?.split_once(' ')?;
    let first = format!("{start} {via} {a}");
    let last = format!("{via} {end} {b}");
    if start != 1 || cities.parse::<u32>().ok()? != end
        || !rows.clone().any(|line| line == first) || !rows.any(|line| line == last)
        || output.lines().nth(1)?.trim().parse::<u32>().ok()? != amount
    {
        return None;
    }
    Some(facts.trim_end())
}

pub fn corrected_example(text: &str) -> Option<String> {
    let question = heading(text, "Question")?.to_lowercase().replace('`', "");
    if question.contains("correction") || check(text) != Check::Contradicted {
        return None;
    }
    let trace = heading(text, "Example")?;
    if let Some((Check::Contradicted, mut patch)) = half_price(&question, &trace) {
        if let Some(sources) = heading(text, "Sources") {
            if let Some(facts) = verified_sample(&sources, &trace) {
                patch.push_str(&format!("\n\n## Sources\n{facts}"));
            }
        }
        return Some(patch);
    }
    let (input, start, end) = endpoints(&question)?;
    let words = dictionary(input, start, end)?;
    let paths = shortest(&words, end)?;
    if paths.count > 16 || paths.distances[paths.end] > 24 {
        return None;
    }
    let mut pending = vec![(paths.end, end.to_string())];
    let mut example = String::from("## Example");
    while let Some((i, suffix)) = pending.pop() {
        if i == 0 {
            example.push_str(&format!("\n\n{suffix}"));
            continue;
        }
        for (j, word) in words.iter().enumerate().rev() {
            if paths.distances[j] == paths.distances[i] - 1 && step_valid(word, words[i]) {
                pending.push((j, format!("{word} → {suffix}")));
            }
        }
    }
    Some(example)
}

fn chains(question: &str, example: &str) -> Option<Check> {
    let (input, start, end) = endpoints(question)?;
    let vocabulary = dictionary(input, start, end).filter(|_| !question.contains("correction"));
    let mut paths = std::collections::BTreeSet::new();
    let mut length = None;
    for field in example.split(['\n', '|', ']']) {
        let Some(i) = field.find(start) else { continue };
        let path = &field[i..];
        if !(path.contains('→')
            || path.contains("->")
            || path.contains(',')
                && (field.contains('[') || path.contains('"') || path.contains('\'')))
        {
            continue;
        }
        let sequence: Vec<_> = path
            .split(|c: char| !c.is_ascii_alphabetic())
            .filter(|s| !s.is_empty())
            .collect();
        if sequence.len() < 2 || sequence.first() != Some(&start) || sequence.last() != Some(&end) {
            continue;
        }
        if !sequence.windows(2).all(|p| step_valid(p[0], p[1]))
            || length.is_some_and(|n| n != sequence.len())
            || vocabulary
                .as_ref()
                .is_some_and(|v| sequence.iter().any(|w| !v.contains(w)))
        {
            return Some(Check::Contradicted);
        }
        length = Some(sequence.len());
        paths.insert(sequence);
    }
    let count = (length?, paths.len());
    let expected = shortest(&vocabulary?, end)?;
    Some(
        if count == (expected.distances[expected.end], expected.count) {
            Check::Matched
        } else {
            Check::Contradicted
        },
    )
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

fn addend(term: &str) -> Option<u64> {
    if let Ok(value) = term.parse() {
        return Some(value);
    }
    let (a, b) = if let Some(inner) = term.strip_prefix('⌊').and_then(|s| s.strip_suffix('⌋')) {
        inner.split_once('/')?
    } else {
        term.strip_prefix(r"\lfloor\frac{")?
            .strip_suffix(r"}\rfloor")?
            .split_once("}{")?
    };
    a.parse::<u64>().ok()?.checked_div(b.parse().ok()?)
}

// An inconsistent substitution is evidence of a mistake. A true sum alone can't verify the route.
fn wrong_sum(math: &str) -> Option<bool> {
    let compact = math
        .split_whitespace()
        .collect::<String>()
        .replace(r"\left", "")
        .replace(r"\right", "");
    let (terms, total) = compact.split_once('=')?;
    let sum = terms
        .split('+')
        .try_fold(0_u64, |sum, term| sum.checked_add(addend(term)?))?;
    Some(sum != total.parse::<u64>().ok()?)
}

fn inconsistent_total(trace: &str) -> bool {
    let mut blocks = trace.split("$$");
    while let Some(prose) = blocks.next() {
        if prose.lines().any(|line| {
            line.trim()
                .strip_prefix('$')
                .and_then(|s| s.strip_suffix('$'))
                .and_then(wrong_sum)
                == Some(true)
        }) || blocks.next().and_then(wrong_sum) == Some(true)
        {
            return true;
        }
    }
    false
}

pub fn check(text: &str) -> Check {
    let (Some(task), Some(trace)) = (heading(text, "Question"), heading(text, "Example")) else {
        return Check::Unknown;
    };
    if inconsistent_total(&trace) {
        return Check::Contradicted;
    }
    let task = task.to_lowercase().replace('`', "");
    if let Some((verdict, _)) = half_price(&task, &trace) {
        return verdict;
    }
    let trace = trace.to_lowercase().replace('`', "");
    if (task.contains("one letter") || task.contains("one-letter")) && task.contains("shortest") {
        return chains(&task, &trace).unwrap_or_default();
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
    fn given_a_longer_route_when_the_coupon_misses_the_best_saving_then_fix_the_illustration() {
        let task = r"## Question
Find the cheapest route.
## Sources
One coupon can halve the price of any single flight, rounded down.
## Example
Illustration: \(1 \xrightarrow{5} 2 \xrightarrow{7} 3 \xrightarrow{4} 4\)

\(5 \xrightarrow{2} 2 \xrightarrow{7} 3 \xrightarrow{4} 4\), total \(2+7+4=13\).";
        assert_eq!(check(task), Check::Contradicted);
        let patch = corrected_example(task).unwrap();
        assert!(patch.contains(r"1 \xrightarrow{5} 2 \xrightarrow{7\to3} 3 \xrightarrow{4} 4"));
        assert!(patch.contains("5 + 3 + 4 = 12"));
        assert!(patch.lines().any(|line| line.starts_with(r"\(1 \xrightarrow")));
        let fixed = super::super::parts::replace(task, &patch, &["Example"]);
        assert_eq!(check(&fixed), Check::Matched);
        for unknown in [
            task.replace(r"\(5 \x", r"\(8 \x"),
            task.replace("{2} 2", "{2} 6"),
            task.replace("2+7+4", "2+6+5"),
            task.replace("2+7+4=13", "2+7+4=14"),
            task.replace("rounded down", "rounded up"),
            task.replace("Illustration: ", "Actual route: "),
        ] {
            assert!(corrected_example(&unknown).is_none());
        }
    }

    #[test]
    fn given_a_route_joined_to_its_discounted_copy_when_the_total_confirms_it_then_show_one_trip() {
        let task = r"## Question
Find the cheapest route.
## Sources
One coupon can halve the price of any single flight, rounded down.
## Example
$1 \xrightarrow{3} 2 \xrightarrow{1} 3 \xrightarrow{3\to1} 2 \xrightarrow{1} 3 \Rightarrow 1+1=2$";
        assert_eq!(check(task), Check::Contradicted);
        let patch = corrected_example(task).unwrap();
        assert_eq!(patch.matches(r"\xrightarrow").count(), 2);
        assert!(patch.contains(r"1 \xrightarrow{3\to1} 2 \xrightarrow{1} 3"));
        assert!(patch.contains("1 + 1 = 2"));
        let fixed = super::super::parts::replace(task, &patch, &["Example"]);
        assert_eq!(check(&fixed), Check::Matched);
        for unknown in [
            task.replace(r"{3\to1} 2", r"{3\to1} 4"),
            task.replace(r"{3\to1}", r"{2\to1}"),
            task.replace("1+1=2", "1+1=3"),
            task.replace("halve", "double"),
        ] {
            assert_eq!(check(&unknown), Check::Unknown);
        }
    }

    #[test]
    fn given_a_nested_example_when_comparing_paid_fares_then_only_repair_the_worked_route() {
        let task = r"## Question
Find the cheapest route.
## Sources
One coupon can halve the price of any single flight, rounded down.
### Example
Input:
~~~text
3 3
1 2 3
2 3 1
1 3 7
~~~
Output:
~~~text
2
~~~

**Assumption:** The example's minimum is \(3\), so its displayed output \(2\) is inconsistent.
## Example
Original route: \(1 \xrightarrow{3} 2 \xrightarrow{1} 3\)

Discounted flight price: \(1 \xrightarrow{1} 0\)

Paid route: \(1 \xrightarrow{3} 2 \xrightarrow{0} 3=3\)";
        assert!(heading(task, "Example").unwrap().starts_with("Original route:"));
        assert_eq!(check(task), Check::Contradicted);
        let patch = corrected_example(task).unwrap();
        let fixed = super::super::parts::replace(task, &patch, &["Example", "Sources"]);
        assert!(fixed.contains("### Example\nInput:"));
        assert!(fixed.contains(r"\xrightarrow{3\to1}"));
        assert!(fixed.contains("1 + 1 = 2"));
        assert!(!fixed.contains("inconsistent"));
        assert_eq!(check(&fixed), Check::Matched);
        for unproved in [
            task.replace("2 3 1", "3 2 1"),
            task.replace(r"minimum is \(3\)", r"minimum is \(1\)"),
            task.replace("inconsistent.", "inconsistent. Assume no cycles."),
        ] {
            let patch = corrected_example(&unproved).unwrap();
            assert!(!patch.contains("## Sources"));
        }
        for unknown in [
            task.replace("any single", "the last"),
            task.replace("{0} 3=3", "{0} 4=3"),
            task.replace("{0} 3=3", "{0} 3=4"),
            task.replace("{1} 0", "{1} 1"),
        ] {
            assert!(corrected_example(&unknown).is_none());
        }
    }

    #[test]
    fn given_a_typeset_fraction_when_comparing_routes_then_verify_the_original_price_and_divisor() {
        let task = r"## Question
Find the cheapest flight route.
## Sources
One coupon can halve the price of any single flight, rounded down.
## Example
Illustration:

$1 \xrightarrow{10} 2 \xrightarrow{20} 3$

$1 \xrightarrow{5} 2 \xrightarrow{20} 3$

$$\left\lfloor\frac{10}{2}\right\rfloor+20=25$$";
        assert_eq!(check(task), Check::Contradicted);
        let patch = corrected_example(task).unwrap();
        assert!(patch.contains("10 + 10 = 20"));
        let fixed = super::super::parts::replace(task, &patch, &["Example"]);
        assert_eq!(check(&fixed), Check::Matched);
        for unknown in [
            task.replace("{10}{2}", "{11}{2}"),
            task.replace("{10}{2}", "{15}{3}"),
            task.replace("{5} 2", "{7} 2"),
            task.replace("Illustration:", "Original:"),
        ] {
            assert_eq!(check(&unknown), Check::Unknown);
        }
    }

    #[test]
    fn given_before_and_after_fares_when_the_discount_is_suboptimal_then_check_the_same_route() {
        let task = r"## Question
Find the cheapest flight route.
## Sources
One coupon can halve the price of any single flight. Its price becomes ⌊x/2⌋.
## Example
**Illustration**

$1 \xrightarrow{10} 3 \xrightarrow{20} 2$

$1 \xrightarrow{5} 3 \xrightarrow{20} 2$

$$5+20=25$$";
        assert_eq!(check(task), Check::Contradicted);
        let patch = corrected_example(task).unwrap();
        assert!(patch.contains(r"1 \xrightarrow{10} 3 \xrightarrow{20\to10} 2"));
        assert!(patch.contains("10 + 10 = 20"));
        let fixed = super::super::parts::replace(task, &patch, &["Example"]);
        assert_eq!(check(&fixed), Check::Matched);
        for unknown in [
            task.replace("**Illustration**", "Input"),
            task.replace("⌊x/2⌋", "⌈x/2⌉"),
            task.replace("{5} 3", "{5} 4"),
            task.replace("{5} 3", r"{10\to5} 3"),
            task.replace("5+20=25", "10+10=20"),
            task.replace("$$5+", "$1 \\xrightarrow{5} 3 \\xrightarrow{20} 2$\n$$5+"),
        ] {
            assert_eq!(check(&unknown), Check::Unknown);
            assert!(corrected_example(&unknown).is_none());
        }
    }

    #[test]
    fn given_an_inline_discount_when_the_wrong_leg_is_cheaper_then_repair_both_diagram_and_sum() {
        let task = r"## Question
Find the cheapest route.
## Sources
One coupon can halve the price of any single flight, rounded down.
## Example
Illustration: \(1 \xrightarrow{4\to2} 2 \xrightarrow{6} 3\)

\[
2+6=8
\]";
        assert_eq!(check(task), Check::Contradicted);
        let patch = corrected_example(task).unwrap();
        assert!(patch.contains(r"1 \xrightarrow{4} 2 \xrightarrow{6\to3} 3"));
        assert!(patch.contains("4 + 3 = 7"));
        let fixed = super::super::parts::replace(task, &patch, &["Example"]);
        assert_eq!(check(&fixed), Check::Matched);
        for unknown in [
            task.replace("Illustration: ", ""),
            task.replace(r"{6}", r"{6\to3}"),
            task.replace("2+6=8", "3+6=9"),
            task.replace("1 \\x", "2 \\x"),
        ] {
            assert_eq!(check(&unknown), Check::Unknown);
            assert!(corrected_example(&unknown).is_none());
        }
    }

    #[test]
    fn given_a_two_leg_illustration_when_the_cheaper_coupon_was_missed_then_correct_the_worked_sum() {
        let task = r"## Question
Find the cheapest route.
## Sources
One coupon can halve the price of any single flight, rounded down.
## Example
### Illustration
$1 \xrightarrow{7} 2 \xrightarrow{5} 3$

$7 + \lfloor 5/2 \rfloor = 9$";
        assert_eq!(check(task), Check::Contradicted);
        let patch = corrected_example(task).unwrap();
        assert!(patch.contains(r"\lfloor 7/2 \rfloor + 5 = 8"));
        let corrected = super::super::parts::replace(task, &patch, &["Example"]);
        assert_eq!(check(&corrected), Check::Matched);
        assert!(corrected_example(&corrected).is_none());
        let tied = task.replace("{7}", "{6}").replace("7 +", "6 +").replace("= 9", "= 8");
        assert_eq!(check(&tied), Check::Matched);
        for unknown in [
            task.replace("any single", "only the second"),
            task.replace("Illustration", "Original"),
            task.replace("{7}", "{x}"),
            task.replace("rounded down", "rounded up"),
        ] {
            assert_eq!(check(&unknown), Check::Unknown);
            assert!(corrected_example(&unknown).is_none());
        }
    }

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
    fn given_a_literal_word_list_when_a_tied_shortest_path_is_missing_then_the_example_needs_repair(
    ) {
        let draft="## Question\nGiven aa, bb and ab, ba, bb, return all shortest paths changing one letter each step\n## Example\naa → ab → bb";
        assert_eq!(check(draft), Check::Contradicted);
        assert_eq!(
            check(&format!("{draft}\naa → ab → bb")),
            Check::Contradicted
        );
        assert_eq!(check(&format!("{draft}\naa → ba → bb")), Check::Matched);
        assert_eq!(
            check(&draft.replace("and ab, ba, bb", "and a dictionary")),
            Check::Unknown
        );
    }

    #[test]
    fn given_an_invalid_step_when_the_dictionary_is_explicit_then_restore_all_ties_without_guessing(
    ) {
        let draft="## Question\nGiven hit, cog and hot, dot, dog, lot, log, cog, return ALL shortest sequences. Change one letter each step.\n## Example\nhit → hot → lot → dog → cog";
        let fixed = corrected_example(draft).unwrap();
        assert_eq!(
            fixed,
            "## Example\n\nhit → hot → dot → dog → cog\n\nhit → hot → lot → log → cog"
        );
        assert!(
            corrected_example(&draft.replace("hot, dot, dog, lot, log, cog", "a list")).is_none()
        );
        assert!(corrected_example(&draft.replace("Given", "Correction: Given")).is_none());
        assert!(corrected_example(&draft.replace("hit, cog", "hit, cog, clues")).is_none());
    }

    #[test]
    fn given_shortest_one_letter_paths_when_a_step_or_tie_is_impossible_then_flag_only_the_example()
    {
        let draft="## Question\nGiven cat, dog and cat, cot, cog, dog return all shortest paths changing one letter each step\n## Example\ncat → cot → cog → dog";
        assert_eq!(check(draft), Check::Matched);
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
