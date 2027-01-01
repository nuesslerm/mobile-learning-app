use super::heading;
use serde::Serialize;

pub(crate) const SECTIONS: [&str; 7] = [
    "Question",
    "Answer",
    "Code",
    "Example",
    "Takeaway",
    "Walkthrough",
    "Cost",
];

#[derive(Debug, Serialize, PartialEq)]
pub struct Edit<'a> {
    pub part: &'static str,
    pub op: &'static str,
    pub offset: usize,
    pub text: &'a str,
}

fn body<'a>(text: &'a str, section: &str) -> Option<&'a str> {
    let (_, part) = text.split_once(&format!("## {section}\n"))?;
    let value = part.split("\n## ").next()?;
    if let Some((before, last)) = value.rsplit_once('\n') {
        if last == "#" || last == "##" {
            return Some(before);
        }
    }
    Some(value)
}

pub fn edits<'a>(old: &str, new: &'a str) -> Vec<Edit<'a>> {
    SECTIONS
        .into_iter()
        .filter_map(|part| {
            let before = body(old, part).unwrap_or_default();
            let after = body(new, part).unwrap_or_default();
            if before == after {
                return None;
            }
            let (op, offset, text) = match after.strip_prefix(before) {
                Some(t) => ("append", before.len(), t),
                None => ("replace", 0, after),
            };
            Some(Edit {
                part,
                op,
                offset,
                text,
            })
        })
        .collect()
}

fn fence<'a>(text: &'a str, language: &str) -> Option<&'a str> {
    ["\x60\x60\x60", "~~~"].iter().find_map(|f| {
        let (_, part) = text.split_once(&format!("{f}{language}\n"))?;
        Some(part.split_once(&format!("\n{f}"))?.0)
    })
}

// Wait only for the language tag, so a missing Code heading can be inserted before
// any of its fence reaches the append-only chat stream.
pub fn code_heading(text: &str) -> std::borrow::Cow<'_, str> {
    let Some((_, answer)) = text.split_once("## Answer\n") else {
        return text.into();
    };
    let mut at = text.len() - answer.len();
    for line in answer.split_inclusive('\n') {
        if line.starts_with("## ") {
            break;
        }
        let tag = line.trim_end();
        if tag.starts_with(['~', '\x60']) {
            let languages = ["~~~python", "~~~python3", "\x60\x60\x60python", "\x60\x60\x60python3"];
            if !line.ends_with('\n') && languages.iter().any(|lang| lang.starts_with(tag)) {
                return text[..at].into();
            }
            if languages.contains(&tag) {
                let mut fixed = text.to_owned();
                fixed.insert_str(at, "## Code\n");
                return fixed.into();
            }
            break;
        }
        at += line.len();
    }
    text.into()
}

pub fn python(text: &str) -> Option<&str> {
    let code = body(text, "Code")?;
    fence(code, "python").or_else(|| fence(code, "python3"))
}

pub fn distinct(one: &str, two: &str) -> bool {
    fn normalized(text: &str) -> String {
        python(text)
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|line| !line.starts_with('#'))
            .flat_map(str::split_whitespace)
            .collect::<Vec<_>>()
            .join(" ")
    }
    let next = normalized(two);
    !next.is_empty() && next != normalized(one)
}

#[derive(Clone, serde::Deserialize, Serialize, Debug, PartialEq)]
pub struct Step {
    pub id: String,
    pub start: usize,
    pub end: usize,
    pub emphasis: Vec<usize>,
}

pub fn steps(text: &str) -> Vec<Step> {
    let Some(code) = python(text) else {
        return Vec::new();
    };
    let mut groups = Vec::<Step>::new();
    for (n, line) in code.lines().enumerate() {
        let comment = line.trim_start().starts_with('#');
        if groups.is_empty() || comment {
            groups.push(Step {
                id: format!("step-{}", groups.len() + 1),
                start: n,
                end: n,
                emphasis: vec![],
            });
        }
        if let Some(group) = groups.last_mut() {
            group.end = n;
            if comment || line.trim_start().starts_with("return ") {
                group.emphasis.push(n);
            }
        }
    }
    groups
}

// Reader diagrams deliberately accept the flowchart subset we can safely display.
fn flowchart(source: &str) -> bool {
    fn node(text: &str) -> bool {
        let text = text.trim();
        let id = text.split('[').next().unwrap_or_default();
        let suffix = &text[id.len()..];
        !id.is_empty()
            && id != "end"
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && (suffix.is_empty()
                || suffix
                    .strip_prefix('[')
                    .and_then(|label| label.strip_suffix(']'))
                    .is_some_and(|label| {
                        !label.is_empty() && !label.contains(['[', ']', '<', '>'])
                    }))
    }
    let mut statements = source
        .split(['\n', ';'])
        .map(str::trim)
        .filter(|l| !l.is_empty());
    let Some(header) = statements.next() else {
        return false;
    };
    let mut words = header.split_whitespace();
    if !matches!(words.next(), Some("graph" | "flowchart"))
        || !matches!(words.next(), Some("LR" | "RL" | "TB" | "TD" | "BT"))
        || words.next().is_some()
    {
        return false;
    }
    let mut edge = false;
    for statement in statements {
        edge |= statement.contains("-->");
        if !statement.split("-->").all(node) {
            return false;
        }
    }
    edge
}

fn empty_example_field(example: &str) -> bool {
    let labels = ["input:", "output:"];
    let mut lines = example
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .peekable();
    while let Some(line) = lines.next() {
        let field = line.trim_matches('*').to_ascii_lowercase();
        if labels.contains(&field.as_str())
            && lines.peek().is_none_or(|next| {
                let next = next.trim_matches('*').to_ascii_lowercase();
                labels.iter().any(|label| next.starts_with(label))
            })
        {
            return true;
        }
    }
    false
}

pub fn design(text: &str) -> bool {
    body(text, "Cost").is_some_and(|cost| cost.trim_start().starts_with("Design trade-off:"))
}

fn unknown_type(name: &str, declared: &std::collections::BTreeSet<&str>) -> bool {
    name.starts_with(char::is_uppercase) && !declared.contains(name) && !declared.contains("*")
}

fn copied_choice(
    field: &ruff_python_ast::StmtAnnAssign,
    union: &ruff_python_ast::ExprBinOp,
    classes: &[&ruff_python_ast::StmtClassDef],
) -> bool {
    use ruff_python_ast::comparable::ComparableExpr;
    let Some(target) = field.target.as_name_expr() else {
        return false;
    };
    let arms = [&union.left, &union.right];
    let Some(choice) = arms.iter().find(|arm| {
        arm.as_subscript_expr()
            .and_then(|ty| ty.value.as_name_expr())
            .is_some_and(|name| name.id.as_str() == "Literal")
    }) else {
        return false;
    };
    let Some(record) = arms.iter().find_map(|arm| arm.as_name_expr()) else {
        return false;
    };
    classes.iter()
        .filter(|class| class.name.as_str() == record.id.as_str())
        .flat_map(|class| &class.body)
        .filter_map(|s| s.as_ann_assign_stmt())
        .any(|other| {
            other.target.as_name_expr().is_some_and(|name| name.id == target.id)
                && ComparableExpr::from(&other.annotation) == ComparableExpr::from(*choice)
        })
}

// Compare the backup's transcription with its implementation before it can cancel the primary.
fn defaults_agree(code: &str, classes: &[&ruff_python_ast::StmtClassDef]) -> bool {
    use ruff_python_ast::comparable::ComparableExpr;
    let header = code.lines().map(str::trim).take_while(|line| line.is_empty() || line.starts_with('#'));
    for record in header.filter_map(|line| line.strip_prefix("# Defaults:")) {
        let Ok(parsed) = ruff_python_parser::parse_expression(record.trim()) else {
            return false;
        };
        let Some(call) = parsed.syntax().body.as_call_expr() else {
            return false;
        };
        let Some(owner) = call.func.as_name_expr() else {
            return false;
        };
        let Some(class) = classes.iter().find(|class| class.name.as_str() == owner.id.as_str()) else {
            return false;
        };
        if !call.arguments.args.is_empty() || call.arguments.keywords.is_empty() {
            return false;
        }
        for item in &call.arguments.keywords {
            let Some(name) = &item.arg else { return false };
            let value = class.body.iter().filter_map(|s| s.as_ann_assign_stmt())
                .find(|f| f.target.as_name_expr().is_some_and(|t| t.id.as_str() == name.as_str()))
                .and_then(|f| f.value.as_deref());
            if !value.is_some_and(|v| ComparableExpr::from(v) == ComparableExpr::from(&item.value)) {
                return false;
            }
        }
    }
    true
}

fn keywords_declared(body: &[ruff_python_ast::Stmt], classes: &[&ruff_python_ast::StmtClassDef]) -> bool {
    let mut calls: Vec<_> = body.iter().filter_map(|stmt| {
        stmt.as_assign_stmt()
            .map(|s| s.value.as_ref())
            .or_else(|| stmt.as_expr_stmt().map(|s| s.value.as_ref()))?
            .as_call_expr()
    }).collect();
    while let Some(call) = calls.pop() {
        calls.extend(call.arguments.args.iter().filter_map(|arg| arg.as_call_expr()));
        calls.extend(call.arguments.keywords.iter().filter_map(|arg| arg.value.as_call_expr()));
        let Some(name) = call.func.as_name_expr() else {
            continue;
        };
        let Some(class) = classes.iter().find(|class| class.name.as_str() == name.id.as_str()) else {
            continue;
        };
        for key in call.arguments.keywords.iter().filter_map(|arg| arg.arg.as_ref()) {
            let declared = class.body.iter().filter_map(|s| s.as_ann_assign_stmt()).any(|field| {
                field.target.as_name_expr().is_some_and(|target| target.id.as_str() == key.as_str())
            });
            if !declared {
                return false;
            }
        }
    }
    true
}

fn relationships(text: &str, screen_backup: bool) -> Vec<String> {
    let Some(code) = python(text) else {
        return Vec::new();
    };
    let Ok(module) = ruff_python_parser::parse_module(code) else {
        return Vec::new();
    };
    let classes: Vec<_> = module
        .syntax()
        .body
        .iter()
        .filter_map(|s| s.as_class_def_stmt())
        .collect();
    let stubs_only = module.syntax().body.iter()
        .chain(classes.iter().flat_map(|class| &class.body))
        .filter_map(|s| s.as_function_def_stmt())
        .all(|function| {
            function.name.as_str() != "__init__"
                && matches!(function.body.as_slice(), [statement]
                if statement.as_expr_stmt().is_some_and(|s| s.value.as_ellipsis_literal_expr().is_some()))
        });
    if !stubs_only {
        return Vec::new();
    }
    if screen_backup && (!defaults_agree(code, &classes) || !keywords_declared(&module.syntax().body, &classes)) {
        return Vec::new();
    }
    let body = &module.syntax().body;
    let imports = body.iter().filter_map(|s| s.as_import_from_stmt()).flat_map(|s| &s.names)
        .map(|a| a.asname.as_ref().unwrap_or(&a.name).as_str());
    let aliases = body.iter().filter_map(|s| s.as_assign_stmt()).flat_map(|s| &s.targets)
        .chain(body.iter().filter_map(|s| s.as_type_alias_stmt()).map(|a| a.name.as_ref()))
        .chain(body.iter().filter_map(|s| s.as_ann_assign_stmt()).map(|a| a.target.as_ref()))
        .filter_map(|t| t.as_name_expr().map(|n| n.id.as_str()));
    let declared: std::collections::BTreeSet<_> = classes.iter().map(|c| c.name.as_str())
        .chain(imports).chain(aliases).collect();
    let mut links = Vec::new();
    let mut settings = std::collections::BTreeSet::new();
    for owner in &classes {
        for field in owner.body.iter().filter_map(|s| s.as_ann_assign_stmt()) {
            // A copied choice with a default can give one setting two conflicting values.
            if screen_backup && field.value.is_some() && field.annotation.as_subscript_expr()
                .is_some_and(|ty| ty.value.as_name_expr().is_some_and(|name| name.id.as_str() == "Literal"))
                && !settings.insert(&code[field.range.start().to_usize()..field.range.end().to_usize()])
            {
                return Vec::new();
            }
            let mut types = vec![field.annotation.as_ref()];
            while let Some(ty) = types.pop() {
                if let Some(union) = ty.as_bin_op_expr().filter(|op| op.op.as_str() == "|") {
                    if screen_backup && field.value.is_some() && copied_choice(field, union, &classes) {
                        return Vec::new();
                    }
                    // A platform type copied from an API signature can make the class fail at import.
                    if [&union.left, &union.right].iter()
                        .filter_map(|arm| arm.as_name_expr())
                        .any(|n| unknown_type(n.id.as_str(), &declared))
                    {
                        return Vec::new();
                    }
                    types.push(&union.right);
                    types.push(&union.left);
                } else if let Some(generic) = ty.as_subscript_expr() {
                    types.push(&generic.slice);
                } else if let Some(tuple) = ty.as_tuple_expr() {
                    types.extend(tuple.elts.iter().rev());
                } else if let Some(name) = ty.as_name_expr().map(|n| n.id.as_str()) {
                    if name != owner.name.as_str()
                        && classes.iter().any(|c| c.name.as_str() == name)
                    {
                        let edge = format!("{} --> {name}", owner.name);
                        if !links.contains(&edge) {
                            links.push(edge);
                        }
                    }
                }
            }
        }
    }
    if screen_backup && classes.iter().any(|class| {
        class.body.iter().any(|stmt| stmt.as_ann_assign_stmt().is_some())
            && !links.iter().any(|link| link.split(" --> ").any(|name| name == class.name.as_str()))
    }) {
        return Vec::new();
    }
    links
}

pub fn design_backup_valid(text: &str) -> Option<bool> {
    let draft = code_heading(text);
    python(&draft)?;
    let question = body(&draft, "Question").is_some_and(|s| !s.trim().is_empty());
    Some(question && !relationships(&draft, true).is_empty())
}

// A bare dataclass instance cannot be another dataclass's field default in Python 3.11+.
// Only rewrite simple zero-argument constructors, keeping frozen types and usage examples intact.
pub fn fresh_defaults(text: &str) -> Option<String> {
    let code = python(text)?;
    let module = ruff_python_parser::parse_module(code).ok()?;
    let classes: Vec<_> = module
        .syntax()
        .body
        .iter()
        .filter_map(|s| s.as_class_def_stmt())
        .filter(|class| {
            class.decorator_list.iter().any(|d| {
                d.expression
                    .as_name_expr()
                    .is_some_and(|n| n.id.as_str() == "dataclass")
            })
        })
        .collect();
    let mut fixed = code.to_owned();
    for owner in classes.iter().rev() {
        for field in owner
            .body
            .iter()
            .rev()
            .filter_map(|s| s.as_ann_assign_stmt())
        {
            let Some(call) = field.value.as_ref().and_then(|v| v.as_call_expr()) else {
                continue;
            };
            let Some(name) = call.func.as_name_expr() else {
                continue;
            };
            if call.arguments.args.is_empty()
                && call.arguments.keywords.is_empty()
                && classes.iter().any(|c| c.name.as_str() == name.id.as_str())
            {
                let range = call.range_start.to_usize()..call.arguments.range.end().to_usize();
                fixed.replace_range(range, &format!("field(default_factory={})", name.id));
            }
        }
    }
    if fixed == code {
        return None;
    }
    if !fixed.lines().any(|line| {
        line.strip_prefix("from dataclasses import ")
            .is_some_and(|names| names.split(',').any(|name| name.trim() == "field"))
    }) {
        let start = fixed.find("from dataclasses import ")?;
        fixed.insert_str(start, "from dataclasses import field\n");
    }
    code_patch(text, code, &fixed)
}

fn code_patch(text: &str, code: &str, fixed: &str) -> Option<String> {
    let section = body(text, "Code")?;
    let offset = section.find(code)?;
    let mut patch = section.to_string();
    patch.replace_range(offset..offset + code.len(), fixed);
    Some(format!("## Code\n{patch}"))
}

// Some exercise sites inject typing names. A standalone interpreter evaluates them
// at function definition time, before the learner can call the solution.
pub fn deferred_hints(text: &str) -> Option<String> {
    let code = python(text)?;
    if !code.contains("class Solution")
        || !code.contains('[')
        || code.contains("from __future__ import annotations")
    {
        return None;
    }
    let parsed = ruff_python_parser::parse_module(code).ok()?;
    let body = &parsed.syntax().body;
    let classes = body.iter().filter_map(|s| s.as_class_def_stmt());
    let imports: Vec<_> = body
        .iter()
        .filter_map(|s| s.as_import_from_stmt())
        .flat_map(|s| &s.names)
        .map(|alias| alias.asname.as_ref().unwrap_or(&alias.name).as_str())
        .collect();
    let mut changes = Vec::new();
    for method in classes
        .clone()
        .filter(|class| class.name.as_str() == "Solution")
        .flat_map(|class| &class.body)
        .filter_map(|s| s.as_function_def_stmt())
    {
        for hint in method
            .parameters
            .iter()
            .filter_map(|p| p.annotation())
            .chain(method.returns.as_deref())
        {
            let Some(sub) = hint.as_subscript_expr() else {
                continue;
            };
            let Some(name) = sub.value.as_name_expr().map(|n| n.id.as_str()) else {
                continue;
            };
            if matches!(
                name,
                "List" | "Optional" | "Dict" | "Set" | "Tuple" | "Union"
            ) && !imports.contains(&name)
                && !imports.contains(&"*")
                && !classes.clone().any(|c| c.name.as_str() == name)
            {
                changes.push(sub.range.start().to_usize()..sub.range.end().to_usize());
            }
        }
    }
    if changes.is_empty() {
        return None;
    }
    let mut fixed = code.to_owned();
    for range in changes.into_iter().rev() {
        let quoted = serde_json::to_string(&code[range.clone()]).ok()?;
        fixed.replace_range(range, &quoted);
    }
    code_patch(text, code, &fixed)
}

pub fn split_design_summary(text: &str) -> Option<String> {
    let bullets: Vec<_> = body(text, "Answer")?.trim().lines().map(str::trim).collect();
    if bullets.len() <= 3 || !bullets.iter().all(|l| l.strip_prefix("- ").is_some_and(|s| !s.trim().is_empty())) {
        return None;
    }
    let details = body(text, "Walkthrough")?.trim();
    Some(format!(
        "## Answer\n{}\n\n## Walkthrough\n{}\n{details}",
        bullets[..2].join("\n"),
        bullets[2..].join("\n"),
    ))
}

pub fn design_summary(text: &str, previous: &str) -> Option<String> {
    let (bullets, details) = body(text, "Answer")?.trim().split_once("\n\n")?;
    let cue = body(previous, "Question")?.trim().split("\n\n").next()?;
    if details.trim().is_empty()
        || cue.lines().count() != 2
        || !cue.lines().all(|l| l.starts_with("- "))
    {
        return None;
    }
    Some(format!(
        "## Question\n{cue}\n\n{details}\n\n## Answer\n{bullets}"
    ))
}

fn design_call(text: &str) -> Option<String> {
    let section = body(text, "Code")?;
    if fence(section, "pseudocode").is_some() {
        return None;
    }
    let code = python(text)?;
    let module = ruff_python_parser::parse_module(code).ok()?;
    let statements = &module.syntax().body;
    let last = statements.last()?;
    let call = last
        .as_assign_stmt()
        .map(|s| s.value.as_ref())
        .or_else(|| last.as_expr_stmt().map(|s| s.value.as_ref()))?
        .as_call_expr()?;
    let name = call.func.as_name_expr()?.id.as_str();
    if !statements
        .iter()
        .filter_map(|s| s.as_class_def_stmt())
        .any(|c| c.name.as_str() == name)
    {
        return None;
    }
    let example = &code[call.range_start.to_usize()..call.arguments.range.end().to_usize()];
    Some(format!("~~~pseudocode\n{example}\n~~~"))
}

pub fn with_design_diagram(text: &str, deadline: bool) -> Option<String> {
    if !design(text) || body(text, "Example").is_some() {
        return None;
    }
    let diagram = design_example(text)?;
    // The chat stream is append-only. Keep the example beside its diagram.
    let mut full = format!("{text}\n\n{diagram}");
    if let Some(call) = design_call(text) {
        full.push_str("\n\n");
        full.push_str(&call);
    }
    if deadline {
        // Only a missing provider acknowledgement is recoverable. Never promote a cut-off sentence.
        let walk = body(text, "Walkthrough")?.trim();
        if !text.trim_end().ends_with(walk)
            || walk.lines().count() != 2
            || !walk.lines().all(|line| line.starts_with("- ") && line.trim_end().ends_with('.'))
            || !problems(&full, true).is_empty()
        {
            return None;
        }
    }
    Some(full)
}

pub fn design_example(text: &str) -> Option<String> {
    let links = relationships(text, false);
    (!links.is_empty()).then(|| {
        format!(
            "## Example\n~~~mermaid\nflowchart LR\n{}\n~~~",
            links.join("\n")
        )
    })
}

fn design_problems(text: &str, invalid: &mut Vec<&'static str>) {
    let answer = body(text, "Answer").unwrap_or_default().trim();
    if !(2..=3).contains(&answer.lines().count())
        || !answer.lines().all(|l| l.trim().starts_with("- "))
    {
        invalid.push("Answer");
    }
    let fields = relationships(text, false);
    if fields.is_empty() || fresh_defaults(text).is_some() {
        invalid.push("Code");
        return;
    }
    let diagram = body(text, "Example")
        .and_then(|e| fence(e, "mermaid"))
        .unwrap_or_default();
    let mut links = diagram
        .split(['\n', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .skip(1)
        .peekable();
    if links.peek().is_none()
        || !links.all(|link| {
            let Some((a, b)) = link.split_once("-->") else {
                return false;
            };
            fields.contains(&format!("{} --> {}", a.trim(), b.trim()))
        })
    {
        invalid.push("Example");
    }
}

pub fn missing_array(text: &str) -> Option<String> {
    let ast = ruff_python_parser::parse_module(python(text)?).ok()?;
    super::indexed::missing(&ast.syntax().body).map(str::to_owned)
}

pub fn unpack_mismatch(text: &str) -> bool {
    python(text)
        .and_then(|code| ruff_python_parser::parse_module(code).ok())
        .is_some_and(|ast| super::unpack::mismatch(&ast.syntax().body))
}

pub fn direction_mismatch(text: &str) -> bool {
    python(text)
        .and_then(|code| ruff_python_parser::parse_module(code).ok())
        .is_some_and(|ast| super::direction::mismatch(text, &ast.syntax().body))
}

pub fn problems(text: &str, requires_code: bool) -> Vec<&'static str> {
    let mut invalid = Vec::new();
    for name in SECTIONS {
        if name == "Code" {
            if !requires_code && body(text, name).is_none() {
                continue;
            }
            if python(text)
                .is_none_or(|v| v.trim().is_empty() || ruff_python_parser::parse_module(v)
                    .map_or(true, |ast| {
                        let body = &ast.syntax().body;
                        super::unpack::mismatch(body)
                            || super::direction::mismatch(text, body)
                            || super::indexed::missing(body).is_some()
                    }))
                || (!design(text) && deferred_hints(text).is_some())
            {
                invalid.push("Code");
            }
        } else if heading(text, name).is_none_or(|s| s.is_empty()) {
            invalid.push(name);
        }
    }
    if let Some(example) = body(text, "Example") {
        let mut bad = empty_example_field(example)
            || super::examples::check(text) == super::examples::Check::Contradicted;
        if example.contains("\x60\x60\x60mermaid") || example.contains("~~~mermaid") {
            let valid = fence(example, "mermaid").is_some_and(flowchart);
            bad |= !valid;
        }
        if bad && !invalid.contains(&"Example") {
            invalid.push("Example");
        }
    }
    if let (Some(code), Some(walk)) = (python(text), body(text, "Walkthrough")) {
        let lines = code.lines().count();
        let groups = steps(text).len();
        let bad = walk.lines().any(|line| {
            let item = line.trim_start_matches([' ', '-', '*']);
            [("Line ", lines), ("step-", groups)]
                .into_iter()
                .any(|(prefix, max)| {
                    item.strip_prefix(prefix)
                        .and_then(|s| {
                            s.split(|c: char| !c.is_ascii_digit())
                                .next()?
                                .parse::<usize>()
                                .ok()
                        })
                        .is_some_and(|n| n == 0 || n > max)
                })
        });
        if bad && !invalid.contains(&"Walkthrough") {
            invalid.push("Walkthrough");
        }
    }
    if design(text) {
        design_problems(text, &mut invalid);
        invalid.sort_unstable();
        invalid.dedup();
    }
    invalid
}

pub fn replace(text: &str, repair: &str, keys: &[&str]) -> String {
    SECTIONS
        .into_iter()
        .chain(["Sources"])
        .filter_map(|key| {
            let original = body(text, key);
            let value = if keys.contains(&key) {
                body(repair, key).or(original)
            } else {
                original
            }?;
            Some(format!("## {key}\n{}", value.trim_end()))
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[cfg(test)]
mod tests {
    #[test]
    fn given_an_undeclared_field_type_when_screening_a_design_then_wait_for_a_runnable_model() {
        let draft = "## Question\nModel a feed\n## Answer\n- Feed owns settings.\n- Supply a location.\n## Code\n~~~python\nfrom dataclasses import dataclass\n@dataclass\nclass Settings:\n  enabled: bool\n@dataclass\nclass Feed:\n  location: str | Address\n  settings: Settings\n~~~\n## Cost\nDesign trade-off: One extra record.";
        assert_eq!(super::design_backup_valid(draft), Some(false));
        assert!(super::problems(draft, true).contains(&"Code"));
        for definition in [
            "from pathlib import Path as Address",
            "Address = str",
            "Address: type = str",
            "class Address: pass",
        ] {
            let fixed = draft.replace("from dataclasses", &format!("{definition}\nfrom dataclasses"));
            assert_eq!(super::design_backup_valid(&fixed), Some(true));
            assert!(!super::problems(&fixed, true).contains(&"Code"));
        }
    }

    #[test]
    fn given_defaults_from_notes_when_a_backup_drops_or_changes_one_then_it_cannot_win() {
        let draft = "## Question\nModel options\n## Answer\n- Panel owns settings.\n- Choose the name.\n## Code\n~~~python\n# Defaults: Settings(name='', limit=0, auto=False)\nclass Settings:\n  name: str = \"\"\n  limit: int = 0\n  auto: bool = False\nclass Panel:\n  settings: Settings\n~~~";
        assert_eq!(super::design_backup_valid(draft), Some(true));
        for change in ["name: str", "name: str = 'demo'", "alias: str = ''"] {
            let mismatch = draft.replace("name: str = \"\"", change);
            assert_eq!(super::design_backup_valid(&mismatch), Some(false));
        }
        let mismatch = draft.replace("auto: bool = False", "auto: bool = True");
        assert_eq!(super::design_backup_valid(&mismatch), Some(false));
    }

    #[test]
    fn given_a_nested_example_when_the_keyword_belongs_to_the_wrong_class_then_the_backup_cannot_win() {
        let design = "## Question\nModel an export\n## Answer\n- Export owns settings.\n- Choose the format.\n## Code\n~~~python\nfrom dataclasses import dataclass\n@dataclass\nclass Settings:\n  name: str = ''\n@dataclass\nclass Export:\n  settings: Settings\n  kind: str = 'csv'\nExport(settings=Settings(kind='json'))\n~~~";
        assert_eq!(super::design_backup_valid(design), Some(false));
        let valid = design.replace("Settings(kind='json')", "Settings(name='daily'), kind='json'");
        assert_eq!(super::design_backup_valid(&valid), Some(true));
    }

    #[test]
    fn given_a_fast_proposal_when_a_setting_has_two_owners_then_keep_waiting_for_the_primary() {
        let start = "## Question\nConfigure reports\n## Code\n~~~python\nclass Preferences:\n  mode: Literal['fast', 'slow'] = 'fast'\n";
        let field = "  mode: Literal['fast', 'slow'] = 'fast'\n";
        for code in [
            format!("class Report:\n  prefs: Preferences\n{field}"),
            "class Report:\n  mode: Literal['fast', 'slow'] | Preferences = ''\n".to_owned(),
            "class Report:\n  mode: Preferences | Literal['fast','slow'] = ''\n".to_owned(),
            format!("class Copy:\n{field}class Report:\n  prefs: Copy | Preferences\n"),
        ] {
            let draft = format!("{start}{code}");
            assert_eq!(super::design_backup_valid(&draft), None);
            assert_eq!(super::design_backup_valid(&format!("{draft}~~~")), Some(false));
        }
        let valid = format!("{start}class Report:\n  prefs: Preferences\n  id: str\n~~~");
        assert_eq!(super::design_backup_valid(&valid), Some(true));
        let missing_question = valid.split_once("## Code").unwrap().1;
        assert_eq!(super::design_backup_valid(&format!("## Code{missing_question}")), Some(false));
    }

    use super::{edits, problems, replace, steps};

    #[test]
    fn given_a_python_solution_under_answer_when_chunks_split_the_fence_then_promote_it_once() {
        let start = "## Question\nRoster\n## Answer\n- Keep shifts together\n- Assign owners\n\n";
        let code = "~~~python\nclass Roster: ...\n~~~\n## Cost\nDesign trade-off: No swaps.";
        let raw = format!("{start}{code}");
        let mut published = String::new();
        for end in 0..=raw.len() {
            let frame = super::code_heading(&raw[..end]);
            assert!(frame.starts_with(&published));
            published = frame.into_owned();
        }
        assert_eq!(published, format!("{start}## Code\n{code}"));
        for other in [
            format!("{start}## Example\n{code}"),
            format!("## Question\n{code}"),
            format!("{start}~~~text\nvalue\n~~~"),
            published,
        ] {
            assert_eq!(super::code_heading(&other), other);
        }
    }

    #[test]
    fn given_a_design_example_when_the_model_stops_then_reuse_the_actual_constructor_call() {
        let design = "## Question\nRoster\n## Answer\n- Keep shifts together\n- Assign owners\n## Code\n~~~python\nclass Shift:\n  owner: str\nclass Roster:\n  shifts: list[Shift]\nplan = Roster(\n  shifts=[Shift(owner='Jo')],\n)\n~~~\n## Sources\nAssign one owner.\n## Cost\nDesign trade-off: No swaps.\n## Takeaway\nChoose one owner\n## Walkthrough\n- Choose an owner.\n- Assign a shift.";
        let full = super::with_design_diagram(design, true).unwrap();
        assert!(full.starts_with(design));
        assert!(full.contains("~~~pseudocode\nRoster(\n  shifts=[Shift(owner='Jo')],\n)\n~~~"));
        assert_eq!(super::python(&full), super::python(design));
        assert_eq!(super::heading(&full, "Sources").unwrap(), "Assign one owner.");
        assert_eq!(full.matches("~~~pseudocode").count(), 1);
        let explicit = design.replace("## Sources", "~~~pseudocode\nCreate roster\n~~~\n## Sources");
        let kept = super::with_design_diagram(&explicit, false).unwrap();
        assert!(kept.contains("Create roster"));
        assert_eq!(kept.matches("~~~pseudocode").count(), 1);
        let arbitrary = design.replace("plan = Roster(", "save(");
        assert!(!super::with_design_diagram(&arbitrary, false).unwrap().contains("pseudocode"));
    }

    #[test]
    fn given_a_type_only_constructor_when_validating_a_design_then_require_usable_code() {
        let design = "## Question\nRoster\n## Answer\n- Keep shifts together\n- Assign owners\n## Code\n~~~python\nfrom typing import overload\nclass Shift:\n  owner: str\nclass Roster:\n  shifts: list[Shift]\n  @overload\n  def __init__(self, shift: Shift): ...\n~~~\n## Cost\nDesign trade-off: No swaps.\n## Takeaway\nChoose one owner\n## Walkthrough\n- Choose an owner.\n- Assign a shift.";
        assert!(super::with_design_diagram(design, true).is_none());
    }

    #[test]
    fn given_a_truncated_design_when_time_expires_then_the_previous_answer_is_not_replaced() {
        let design = "## Question\nSchedule\n## Answer\n- Assign shifts\n- Choose an owner\n## Code\n~~~python\nclass Shift:\n  owner: str\nclass Roster:\n  shifts: list[Shift]\n~~~\n## Cost\nDesign trade-off: No swaps.\n## Takeaway\nChoose one owner\n## Walkthrough\n- Choose an owner.\n- Assign a shift.";
        assert!(super::with_design_diagram(design, true).is_some());
        for truncated in [design.trim_end_matches('.'), design.split("- Assign a shift").next().unwrap()] {
            assert!(super::with_design_diagram(truncated, true).is_none());
        }
        let broken = design.replace("owner: str", "owner: ");
        assert!(super::with_design_diagram(&broken, true).is_none());
    }

    #[test]
    fn given_separate_sources_when_repairing_code_then_the_next_revision_keeps_the_facts() {
        let raw = "## Question\nModel options\n## Answer\nChoose a type\n## Sources\nClassic is the default.\n## Code\nBroken";
        let fixed = replace(raw, "## Code\n~~~python\nx = 1\n~~~", &["Code"]);
        assert_eq!(super::heading(&fixed, "Question").unwrap(), "Model options\n\nClassic is the default.");
        assert_eq!(super::heading(&fixed, "Answer").unwrap(), "Choose a type");
        assert_eq!(fixed.matches("Classic is the default.").count(), 1);
    }

    #[test]
    fn given_design_notes_when_reviewed_then_models_diagram_and_bullets_agree() {
        let design = "## Question\nSchedule shifts\n## Answer\n- A roster assigns shifts\n- Each shift has one owner\n## Code\n~~~python\nclass Shift:\n  owner: str\nclass Roster:\n  shifts: list[Shift]\n~~~\n## Example\n~~~mermaid\nflowchart LR\nRoster --> Shift\n~~~\n## Takeaway\nKeep ownership explicit\n## Walkthrough\nAssign one owner\n## Cost\nDesign trade-off: simple scheduling, no swaps.";
        assert!(problems(design, true).is_empty());
        for broken in [
            "Shift --> Roster",
            "Roster --> Employee",
            "Roster --> Roster",
            "Roster --> Shift[Employee]",
            "Roster owns shifts",
        ] {
            assert_eq!(
                problems(&design.replace("Roster --> Shift", broken), true),
                ["Example"]
            );
        }
        let shared = design
            .replace(
                "class Shift:",
                "from dataclasses import dataclass\n@dataclass\nclass Shift:",
            )
            .replace("owner: str", "owner: str = 'Jo'")
            .replace("class Roster:", "@dataclass\nclass Roster:")
            .replace("shifts: list[Shift]", "shift: Shift = Shift()");
        assert_eq!(problems(&shared, true), ["Code"]);
        let safe = shared
            .replace(
                "dataclasses import dataclass",
                "dataclasses import dataclass, field",
            )
            .replace(
                "shift: Shift = Shift()",
                "shift: Shift = field(default_factory=Shift)",
            );
        assert!(problems(&safe, true).is_empty());
        let patch = super::fresh_defaults(&shared).unwrap();
        let fixed = replace(&shared, &patch, &["Code"]);
        assert!(fixed.contains("shift: Shift = field(default_factory=Shift)"));
        assert!(fixed.contains("from dataclasses import field"));
        assert!(problems(&fixed, true).is_empty());
        assert!(problems(
            &shared.replacen("@dataclass", "@dataclass(frozen=True)", 1),
            true
        )
        .is_empty());
        let stub = design.replace(
            "shifts: list[Shift]",
            "shifts: list[Shift]\n  def assign(self, shift: Shift) -> None: ...",
        );
        assert!(problems(&stub, true).is_empty());
        let invented = stub.replace(
            "None: ...",
            "None:\n    if not shift.owner:\n      raise ValueError()",
        );
        assert_eq!(problems(&invented, true), ["Code"]);
        for ty in [
            "Shift | None",
            "None | Shift",
            "list[Shift] | None",
            "Optional[Shift]",
            "Shift | str | None",
            "str | Shift | None",
            "Union[str, Shift, None]",
            "dict[str, list[Shift]]",
        ] {
            assert!(problems(&design.replace("list[Shift]", ty), true).is_empty());
        }
        let revision = design
            .replace("## Question\nSchedule shifts\n", "")
            .replace("## Code", "\nAssign one owner per shift.\n## Code");
        let patch = super::design_summary(
            &revision,
            "## Question\n- Schedule shifts\n- One owner\n\nOld notes",
        )
        .unwrap();
        let fixed = replace(&revision, &patch, &["Question", "Answer"]);
        assert!(problems(&fixed, true).is_empty());
        assert_eq!(
            super::heading(&fixed, "Question").unwrap(),
            "- Schedule shifts\n- One owner\n\nAssign one owner per shift."
        );
        let backwards = design.replace("Roster --> Shift", "Shift --> Roster");
        let patch = super::design_example(&backwards).unwrap();
        assert!(problems(&replace(&backwards, &patch, &["Example"]), true).is_empty());
        let algorithm = replace(design, "## Code\n~~~python\nprint(0)\n~~~", &["Code"]);
        assert!(problems(&algorithm, true).contains(&"Code"));
        assert_eq!(
            problems(
                &replace(design, "## Answer\nAssign shifts", &["Answer"]),
                true
            ),
            ["Answer"]
        );
    }

    #[test]
    fn given_a_wrong_worked_total_when_the_program_is_valid_then_repair_only_the_example() {
        let draft = "## Question\nApply one coupon\n## Answer\nTry each fare\n## Code\n~~~python\nprint(2)\n~~~\n## Example\nRoute: $1 \\xrightarrow{3} 2 \\xrightarrow{1} 3$\n\n$$\n1+\\left\\lfloor\\frac{3}{2}\\right\\rfloor+1=2\n$$\n## Takeaway\nRound down\n## Walkthrough\nHalve the first fare\n## Cost\nO(1)";
        assert_eq!(problems(draft, true), ["Example"]);
        let fixed = draft.replace("1+\\left", "0+\\left");
        assert!(problems(&fixed, true).is_empty());
        for expression in ["$1 + 1 = 3$", "$$4 + 5 = 3$$", "$$0+⌊3/2⌋+1=3$$"] {
            let bad = replace(draft, &format!("## Example\n{expression}"), &["Example"]);
            assert_eq!(problems(&bad, true), ["Example"]);
        }
        for expression in [
            "$x + 1 = 3$",
            "$$1+1=2$$",
            "$$1+⌊3/0⌋=2$$",
            "$$18446744073709551615+1=0$$",
            "1 + 1 = 3 is false",
        ] {
            let unknown = replace(draft, &format!("## Example\n{expression}"), &["Example"]);
            assert!(problems(&unknown, true).is_empty());
        }
    }

    #[test]
    fn given_no_captured_example_when_the_model_declines_then_only_the_example_needs_repair() {
        let draft = "## Question\nApply one coupon\n## Answer\nHalve one fare\n## Example\nInput:\nOutput:\nThe captured example values are not visible, so no numerical input or output can be verified.\n## Takeaway\nRound down\n## Walkthrough\nApply\n## Cost\nO(1)";
        assert_eq!(problems(draft, false), ["Example"]);
        let supplied = replace(draft, "## Example\nIllustration\n7 → 3", &["Example"]);
        assert!(problems(&supplied, false).is_empty());
        let multiline = replace(draft, "## Example\nInput:\n7\nOutput:\n3", &["Example"]);
        assert!(problems(&multiline, false).is_empty());
    }

    #[test]
    fn given_unimported_type_hints_when_settling_a_solution_then_defer_only_missing_annotations() {
        let task = "## Question\nWords\n## Answer\nMatch words\n## Code\n~~~python\nfrom typing import List\nclass Solution:\n  def path(self, root: Optional[TreeNode]) -> List[int]:\n    return []\n~~~\n## Example\nEmpty tree\n## Takeaway\nStop\n## Walkthrough\nReturn empty\n## Cost\nO(1)";
        assert_eq!(problems(task, true), ["Code"]);
        let corrected = super::deferred_hints(task).unwrap();
        let fixed = replace(task, &corrected, &["Code"]);
        assert_eq!(
            super::python(&fixed).unwrap(),
            super::python(task)
                .unwrap()
                .replace("Optional[TreeNode]", "\"Optional[TreeNode]\"")
        );
        assert!(problems(&fixed, true).is_empty());
        let words = task
            .replace("from typing import List\n", "")
            .replace("Optional[TreeNode]", "List[str]");
        let fixed = replace(&words, &super::deferred_hints(&words).unwrap(), &["Code"]);
        assert_eq!(
            super::python(&fixed).unwrap(),
            super::python(&words)
                .unwrap()
                .replace("List[str]", "\"List[str]\"")
                .replace("List[int]", "\"List[int]\"")
        );
        assert!(problems(&fixed, true).is_empty());
        let imported = task
            .replace("import List", "import Optional, List")
            .replace("TreeNode", "int");
        assert!(problems(&imported, true).is_empty());
    }

    #[test]
    fn given_an_indexed_read_when_the_array_was_never_bound_then_request_code_repair() {
        let task = "## Code\n~~~python\ndef solve(target):\n  for edge in range(len(target)):\n    a = source[edge]\n    b = target[edge]\n    print(a, b)\n~~~";
        assert!(problems(task, true).contains(&"Code"));
        for correct in [
            task.replace("solve(target)", "solve(target, source)"),
            task.replace("def solve", "from inputs import starts as source\ndef solve"),
            task.replace("def solve", "from inputs import *\ndef solve"),
            task.replace("  for", "  source = [0] * len(target)\n  for"),
            task.replace("  for", "  source = target\n  for"),
            task.replace("  for", "  source, other = target, []\n  for"),
            task.replace("a = source[edge]", "a = list[int]"),
            task.replace("def solve", "source = [1]\ndef solve"),
        ] {
            assert!(!problems(&correct, true).contains(&"Code"), "{correct}");
        }
    }

    #[test]
    fn given_one_way_routes_when_code_invents_return_edges_then_request_a_repair() {
        let task = "## Question\nFind the cheapest route.\n## Sources\nEach connection is unidirectional.\n## Answer\nFind the cheapest legs\n## Code\n~~~python\ndef solve(edges):\n  for a, b, cost in edges:\n    graph[a].append((b, cost))\n    graph[b].append((a, cost))\n~~~\n## Example\nOne\n## Takeaway\nTwo\n## Walkthrough\nAdd\n## Cost\nO(1)";
        assert_eq!(problems(task, true), ["Code"]);
        for corrected in [
            task.replace("graph[b]", "reverse[b]"),
            task.replace("unidirectional", "undirected"),
            task.replace("unidirectional", "not unidirectional"),
            task.replace("cheapest route", "weakly connected components"),
            task.replace("(a, cost)", "(a, return_fare)"),
            task.replace("    graph[b]", "    if two_way:\n      graph[b]"),
        ] {
            assert!(problems(&corrected, true).is_empty(), "{corrected}");
        }
    }

    #[test]
    fn given_pairs_in_each_bucket_when_a_generator_reads_triples_then_request_code_repair() {
        let task = "## Code\n~~~python\ndef solve():\n  rows = [[] for _ in range(n)]\n  for i, j, cost in edges:\n    rows[i].append((j, cost))\n  return min(c for a, b, c in rows[1])\n~~~";
        assert!(super::problems(task, true).contains(&"Code"));
        for fix in [
            "for b, c in rows[1]",
            "for *rest, c in rows[1]",
            "for a, b, c in edges",
            "for a, b, c in rows[1:]",
        ] {
            let revised = task.replace("for a, b, c in rows[1]", fix);
            assert!(!super::problems(&revised, true).contains(&"Code"));
        }
        let mixed = task.replace("  return", "  rows[1].append((0, 1, 2))\n  return");
        assert!(!super::problems(&mixed, true).contains(&"Code"));
        let overwritten = task.replace("  return", "  rows = other\n  return");
        assert!(!super::problems(&overwritten, true).contains(&"Code"));
    }

    #[test]
    fn given_a_complete_fence_when_python_is_malformed_then_only_code_needs_repair() {
        let draft = "## Question\nSum\n## Answer\nAdd\n## Code\n~~~python\ndef add(a,b)\n  return a+b\n~~~\n## Example\nOne\n## Takeaway\nTwo\n## Walkthrough\nAdd\n## Cost\nO(1)";
        assert_eq!(problems(draft, true), ["Code"]);
        let corrected = draft.replace("a,b)", "a,b):");
        assert!(problems(&corrected, true).is_empty());
    }

    #[test]
    fn given_a_shorter_replacement_when_step_or_line_references_are_stale_then_recheck_the_walkthrough(
    ) {
        let previous = "## Question\nSum\n## Answer\nAdd\n## Code\n~~~python\na=1\n# Add\na+=1\n~~~\n## Example\nOne\n## Takeaway\nTwo\n## Walkthrough\nstep-2 Add\nLine 3 increases a\n## Cost\nO(1)";
        assert!(problems(previous, true).is_empty());
        assert_eq!(
            problems(&previous.replace("# Add\na+=1", ""), true),
            ["Walkthrough"]
        );
    }

    #[test]
    fn given_mermaid_when_parsing_then_reject_invalid_nodes_and_missing_edges() {
        assert!(super::flowchart("flowchart LR\nA[start] --> B --> C[end]"));
        assert!(!super::flowchart("graph XY\nA-->B"));
        assert!(!super::flowchart("graph TB\nA-->B[end"));
        assert!(!super::flowchart("graph TD\nA-->-->C"));
    }

    #[test]
    fn given_a_mid_function_prefix_when_it_grows_then_the_offset_counts_utf8_bytes() {
        let before = "## Code\n~~~python\n# λ";
        let after = format!("{before}\nreturn x");
        let delta = edits(before, &after);
        assert_eq!(delta[0].part, "Code");
        assert_eq!(delta[0].offset, "~~~python\n# λ".len());
        assert_eq!(delta[0].text, "\nreturn x");
    }

    #[test]
    fn given_an_interrupted_diagram_when_repaired_then_valid_code_and_ranges_are_preserved() {
        let text = "## Code\n~~~python\n# Count\nreturn n\n~~~\n## Example\nTrace\n~~~mermaid\ngraph LR\na-->";
        assert!(problems(text, true).contains(&"Example"));
        let repaired = replace(
            text,
            "## Code\ncorrupt\n## Example\nTrace\n~~~mermaid\ngraph LR\na-->b\n~~~",
            &["Example"],
        );
        assert!(!problems(&repaired, true).contains(&"Example"));
        assert_eq!(steps(&repaired), steps(text));
        assert_eq!(steps(text)[0].end, 1);
        assert!(repaired.contains("return n"));
    }
}
