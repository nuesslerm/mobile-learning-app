//! How many ways lead through a Rust function, counted as `complexity` counts them in the TypeScript code (`.oxlintrc.json`): each `if`, loop,
//! `&&`, `||`, match guard and `let … else` is one more, and a `match` is one whatever its arms. `?` and a macro's own branches do not count.
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

#[derive(Debug, PartialEq)]
pub(crate) struct Function {
    pub name: String,
    pub line: usize,
    pub branches: usize,
}

#[derive(Default)]
struct Walk {
    open: Vec<Function>,
    closed: Vec<Function>,
}

fn is_test(attributes: &[syn::Attribute]) -> bool {
    attributes.iter().any(|attribute| match &attribute.meta {
        syn::Meta::Path(path) => path.segments.last().is_some_and(|part| part.ident == "test"),
        syn::Meta::List(list) => (list.path.is_ident("cfg") && list.tokens.to_string() == "test") || list.path.segments.last().is_some_and(|part| part.ident == "test"),
        syn::Meta::NameValue(_) => false,
    })
}

impl Walk {
    fn branch(&mut self) {
        if let Some(function) = self.open.last_mut() {
            function.branches += 1;
        }
    }

    fn function(&mut self, name: String, at: proc_macro2::Span, body: impl FnOnce(&mut Self)) {
        self.open.push(Function { name, line: at.start().line, branches: 1 });
        body(self);
        self.closed.extend(self.open.pop());
    }
}

impl<'ast> Visit<'ast> for Walk {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if !is_test(&item.attrs) {
            visit::visit_item_mod(self, item);
        }
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        if !is_test(&item.attrs) {
            self.function(item.sig.ident.to_string(), item.sig.span(), |walk| visit::visit_item_fn(walk, item));
        }
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        if !is_test(&item.attrs) {
            self.function(item.sig.ident.to_string(), item.sig.span(), |walk| visit::visit_impl_item_fn(walk, item));
        }
    }

    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        self.function(item.sig.ident.to_string(), item.sig.span(), |walk| visit::visit_trait_item_fn(walk, item));
    }

    fn visit_expr_closure(&mut self, closure: &'ast syn::ExprClosure) {
        let owner = self.open.last().map(|function| format!("a closure in {}", function.name.trim_start_matches("a closure in "))).unwrap_or_else(|| "a closure".into());
        self.function(owner, closure.span(), |walk| visit::visit_expr_closure(walk, closure));
    }

    fn visit_expr(&mut self, expression: &'ast syn::Expr) {
        let branches = match expression {
            syn::Expr::If(_) | syn::Expr::While(_) | syn::Expr::ForLoop(_) | syn::Expr::Loop(_) | syn::Expr::Match(_) => true,
            syn::Expr::Binary(binary) => matches!(binary.op, syn::BinOp::And(_) | syn::BinOp::Or(_)),
            _ => false,
        };
        if branches {
            self.branch();
        }
        visit::visit_expr(self, expression);
    }

    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        if arm.guard.is_some() {
            self.branch();
        }
        visit::visit_arm(self, arm);
    }

    fn visit_local_init(&mut self, init: &'ast syn::LocalInit) {
        if init.diverge.is_some() {
            self.branch();
        }
        visit::visit_local_init(self, init);
    }
}

/// Every function and closure of a source file but its tests.
pub(crate) fn functions(source: &str) -> Result<Vec<Function>, String> {
    let file = syn::parse_file(source).map_err(|error| format!("line {}: {error}", error.span().start().line))?;
    let mut walk = Walk::default();
    walk.visit_file(&file);
    Ok(walk.closed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counted(source: &str) -> Vec<(String, usize)> {
        functions(source).unwrap().into_iter().map(|function| (function.name, function.branches)).collect()
    }

    #[test]
    fn given_branches_of_every_kind_when_they_are_counted_then_a_match_is_one_and_an_error_passed_on_is_none() {
        let source = "fn f(a: bool, b: bool, n: Option<u8>) -> Result<u8, ()> {\n if a && b || a {}\n for _ in 0..2 {}\n while a {}\n loop { break }\n let Some(x) = n else { return Err(()) };\n g()?;\n match x { 0 => {} 1 if a => {} 2 => {} _ => {} }\n Ok(1)\n}";
        assert_eq!(counted(source), [("f".to_string(), 10)]);
    }

    #[test]
    fn given_a_closure_and_a_nested_function_when_they_are_counted_then_each_stands_for_itself() {
        let source = "impl T { fn outer(&self) { if a {} let g = |x: u8| if x > 1 && x < 3 { 1 } else { 0 }; fn inner() { if b {} } } }";
        assert_eq!(counted(source), [("a closure in outer".to_string(), 3), ("inner".to_string(), 2), ("outer".to_string(), 2)]);
    }

    #[test]
    fn given_tests_in_a_file_when_it_is_counted_then_they_are_left_out() {
        let source = "fn f() {}\n#[test] fn t() { if a {} }\n#[tokio::test] async fn u() { if a {} }\n#[cfg(test)] mod tests { fn helper() { if a {} } }";
        assert_eq!(counted(source), [("f".to_string(), 1)]);
    }
}
