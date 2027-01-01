use ruff_python_ast::{
    visitor::{self, Visitor},
    Alias, Expr, ExprContext, Parameter, Stmt,
};
use std::collections::HashSet;

// Accept a possible binding anywhere. Only flag direct reads indexed by the loop variable.
#[derive(Default)]
struct Arrays<'a> {
    bound: HashSet<&'a str>,
    reads: Vec<&'a str>,
    uncertain: bool,
}

impl<'a> Visitor<'a> for Arrays<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if let Some(function) = stmt.as_function_def_stmt() {
            self.bound.insert(function.name.as_str());
        }
        if let Some(class) = stmt.as_class_def_stmt() {
            self.bound.insert(class.name.as_str());
        }
        self.uncertain |= matches!(stmt, Stmt::Match(_) | Stmt::Try(_) | Stmt::TypeAlias(_));
        if let Some(loop_) = stmt.as_for_stmt() {
            if let Some(index) = loop_.target.as_name_expr() {
                for read in loop_.body.iter().filter_map(|line| {
                    let sub = line.as_assign_stmt()?.value.as_subscript_expr()?;
                    (sub.slice.as_name_expr()?.id == index.id)
                        .then_some(sub.value.as_name_expr()?.id.as_str())
                }) {
                    self.reads.push(read);
                }
            }
        }
        visitor::walk_stmt(self, stmt);
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Name(name) = expr {
            if name.ctx == ExprContext::Store {
                self.bound.insert(name.id.as_str());
            }
            self.uncertain |= matches!(name.id.as_str(), "exec" | "globals" | "locals");
        }
        visitor::walk_expr(self, expr);
    }

    fn visit_parameter(&mut self, param: &'a Parameter) {
        self.bound.insert(param.name.as_str());
        visitor::walk_parameter(self, param);
    }

    fn visit_alias(&mut self, alias: &'a Alias) {
        self.uncertain |= alias.name.as_str() == "*";
        let id = alias.asname.as_ref().unwrap_or(&alias.name);
        self.bound
            .insert(id.as_str().split('.').next().unwrap_or_default());
    }
}

pub(super) fn missing(body: &[Stmt]) -> Option<&str> {
    let mut arrays = Arrays::default();
    arrays.visit_body(body);
    if arrays.uncertain {
        return None;
    }
    arrays.reads.into_iter().find(|name| {
        !arrays.bound.contains(name)
            && !matches!(
                *name,
                "list"
                    | "dict"
                    | "tuple"
                    | "type"
                    | "set"
                    | "frozenset"
                    | "enumerate"
                    | "zip"
                    | "memoryview"
                    | "reversed"
                    | "filter"
                    | "map"
                    | "__builtins__"
                    | "__name__"
                    | "__file__"
                    | "__annotations__"
            )
    })
}
