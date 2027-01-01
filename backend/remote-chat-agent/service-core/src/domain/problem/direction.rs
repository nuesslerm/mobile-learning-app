use ruff_python_ast::{
    visitor::{self, Visitor},
    Stmt,
};

fn edge(stmt: &Stmt) -> Option<(&str, &str, &str, &str)> {
    let call = stmt.as_expr_stmt()?.value.as_call_expr()?;
    let method = call.func.as_attribute_expr()?;
    if method.attr.as_str() != "append" {
        return None;
    }
    let sub = method.value.as_subscript_expr()?;
    let [to, cost] = call
        .arguments
        .args
        .first()?
        .as_tuple_expr()?
        .elts
        .as_slice()
    else {
        return None;
    };
    Some((
        sub.value.as_name_expr()?.id.as_str(),
        sub.slice.as_name_expr()?.id.as_str(),
        to.as_name_expr()?.id.as_str(),
        cost.as_name_expr()?.id.as_str(),
    ))
}

struct Mirrored(bool);

impl<'a> Visitor<'a> for Mirrored {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if let Some(loop_) = stmt.as_for_stmt() {
            // Only consecutive unconditional writes to the very same adjacency list.
            self.0 |= loop_.body.windows(2).any(|pair| {
                let Some((graph, from, to, cost)) = edge(&pair[0]) else {
                    return false;
                };
                from != to && edge(&pair[1]) == Some((graph, to, from, cost))
            });
        }
        if !self.0 {
            visitor::walk_stmt(self, stmt);
        }
    }
}

pub(super) fn mismatch(text: &str, body: &[Stmt]) -> bool {
    let Some(question) = super::heading(text, "Question") else {
        return false;
    };
    let task = question.to_ascii_lowercase();
    let mentions = |terms: &[&str]| terms.iter().any(|term| task.contains(term));
    if !mentions(&[
        "cheapest route",
        "cheapest flight",
        "minimum-price route",
        "minimum-price flight",
        "shortest path",
    ]) || !mentions(&[
        "is unidirectional",
        "are unidirectional",
        "is one-way",
        "are one-way",
        "a directed graph",
    ]) || mentions(&[
        "undirected",
        "bidirectional",
        "two-way",
        "both directions",
        "ignore direction",
        "reverse any",
        "reverse one",
        "not a directed graph",
    ]) {
        return false;
    }
    let mut mirrored = Mirrored(false);
    mirrored.visit_body(body);
    mirrored.0
}
