//! Catch an adjacency row being read as a full edge list without running learner code.

use ruff_python_ast::{
    visitor::{self, Visitor},
    Comprehension, Expr, Stmt,
};
use std::collections::BTreeMap;

#[derive(Default)]
struct Row {
    initialized: usize,
    references: usize,
    recognized: usize,
    writes: Vec<usize>,
    reads: Vec<usize>,
}

impl Row {
    fn mismatch(&self) -> bool {
        let Some(width) = self.writes.first() else {
            return false;
        };
        self.initialized == 1
            && self.references == self.recognized
            && self.writes.iter().all(|w| w == width)
            && self.reads.iter().any(|w| w != width)
    }
}

#[derive(Default)]
struct Rows<'a> {
    values: BTreeMap<&'a str, Row>,
    nested: bool,
}

fn width(tuple: &Expr) -> Option<usize> {
    let values = &tuple.as_tuple_expr()?.elts;
    (!values.iter().any(Expr::is_starred_expr)).then_some(values.len())
}

impl<'a> Rows<'a> {
    fn index(&mut self, expr: &'a Expr) -> Option<&mut Row> {
        let sub = expr.as_subscript_expr()?;
        if sub.slice.is_slice_expr() || !sub.ctx.is_load() {
            return None;
        }
        let name = sub.value.as_name_expr()?.id.as_str();
        let row = self.values.entry(name).or_default();
        row.recognized += 1;
        Some(row)
    }

    fn unpack(&mut self, target: &Expr, iter: &'a Expr) {
        if let Some(size) = width(target) {
            if let Some(row) = self.index(iter) {
                row.reads.push(size);
            }
        }
    }

    fn append(&mut self, expr: &'a Expr) -> Option<()> {
        let call = expr.as_call_expr()?;
        let method = call.func.as_attribute_expr()?;
        if method.attr.as_str() != "append" {
            return None;
        }
        let size = width(call.arguments.args.first()?)?;
        self.index(&method.value)?.writes.push(size);
        Some(())
    }
}

impl<'a> Visitor<'a> for Rows<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if let Some(function) = stmt.as_function_def_stmt() {
            self.nested |= mismatch(&function.body);
            return;
        }
        if let Some(for_loop) = stmt.as_for_stmt() {
            self.unpack(&for_loop.target, &for_loop.iter);
        }
        if let Some(assign) = stmt.as_assign_stmt() {
            if let ([Expr::Name(name)], Some(list)) =
                (assign.targets.as_slice(), assign.value.as_list_comp_expr())
            {
                if list
                    .elt
                    .as_list_expr()
                    .is_some_and(|inner| inner.elts.is_empty())
                {
                    let row = self.values.entry(name.id.as_str()).or_default();
                    row.initialized += 1;
                    row.recognized += 1;
                }
            }
        }
        visitor::walk_stmt(self, stmt);
    }

    fn visit_comprehension(&mut self, comp: &'a Comprehension) {
        self.unpack(&comp.target, &comp.iter);
        visitor::walk_comprehension(self, comp);
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Some(name) = expr.as_name_expr() {
            self.values.entry(name.id.as_str()).or_default().references += 1;
        }
        let _ = self.append(expr);
        visitor::walk_expr(self, expr);
    }
}

pub(super) fn mismatch(body: &[Stmt]) -> bool {
    let mut rows = Rows::default();
    rows.visit_body(body);
    rows.nested || rows.values.values().any(Row::mismatch)
}
