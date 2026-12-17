use std::fmt::Write;

use crate::cor::{
    BindingNameId, BoundNameId, Expression, ExpressionId, Function, FunctionSourceMap, Program,
    SourceMap,
};
use crate::syntax::cst;
use crate::util::arena::ArenaId;
use crate::util::printer::Printer;

impl Program {
    pub fn pretty_printer(&self) -> PrettyPrinter<'_> {
        PrettyPrinter::new(self)
    }
}

pub struct PrettyPrinter<'cor> {
    program: &'cor Program,
    indent_width: usize,
    expression_ids: bool,
    spans: Option<(&'cor cst::Module<'cor>, &'cor SourceMap)>,
}

impl<'cor> PrettyPrinter<'cor> {
    pub fn new(program: &'cor Program) -> Self {
        Self {
            program,
            indent_width: 2,
            expression_ids: false,
            spans: None,
        }
    }

    pub fn indent_width(mut self, width: usize) -> Self {
        self.indent_width = width;
        self
    }

    pub fn show_expression_ids(mut self, show: bool) -> Self {
        self.expression_ids = show;
        self
    }

    pub fn show_spans(
        mut self,
        module: &'cor cst::Module<'cor>,
        source_map: &'cor SourceMap,
    ) -> Self {
        self.spans = Some((module, source_map));
        self
    }

    pub fn print(self) -> String {
        let mut printer = Printer::new(self.indent_width);
        write!(printer, "[program]").unwrap();

        let functions = self.program.functions.iter_with_ids();
        if functions.len() > 0 {
            printer.indented(|p| {
                for (id, function) in functions {
                    p.newline();

                    let function_source = self
                        .spans
                        .map(|(module, source_map)| (module, source_map.functions.get(id)));

                    FunctionPrinter {
                        function,
                        expression_ids: self.expression_ids,
                        spans: function_source,
                    }
                    .print(p);
                }
            });
        }

        printer.finish()
    }
}

struct FunctionPrinter<'a> {
    function: &'a Function,
    expression_ids: bool,
    spans: Option<(&'a cst::Module<'a>, &'a FunctionSourceMap)>,
}

impl FunctionPrinter<'_> {
    fn print(&self, p: &mut Printer) {
        write!(p, "[function] {:?}", self.function.name).unwrap();

        p.indented(|p| {
            p.newline();
            write!(p, "[parameters]").unwrap();
            if !self.function.parameters.is_empty() {
                p.indented(|p| {
                    for &id in &self.function.parameters {
                        p.newline();
                        self.print_binding_name(p, id);
                    }
                });
            }

            p.newline();
            write!(p, "[body]").unwrap();
            p.indented(|p| {
                p.newline();
                self.print_expression(p, self.function.body);
            });
        });
    }

    fn print_expression(&self, p: &mut Printer, id: ExpressionId) {
        if self.expression_ids {
            write!(p, "e{} ", id.index()).unwrap();
        }

        let expression = self.function.expressions.get(id);

        let children: Vec<ExpressionId> = match expression {
            Expression::IntegerLiteral(value) => {
                write!(p, "[integer literal] {value}").unwrap();
                vec![]
            }
            Expression::Name(name) => {
                write!(p, "[name] ").unwrap();
                self.print_bound_name(p, *name);
                vec![]
            }
            Expression::LocalBinding { name, initializer } => {
                write!(p, "[local binding] ").unwrap();
                self.print_binding_name(p, *name);
                vec![*initializer]
            }
            Expression::Assignment { lhs, rhs } => {
                write!(p, "[assignment]").unwrap();
                vec![*lhs, *rhs]
            }
            Expression::BuiltinCall {
                operator,
                arguments,
            } => {
                write!(p, "[builtin call] {operator}").unwrap();
                arguments.clone()
            }
            Expression::FunctionCall { name, arguments } => {
                write!(p, "[function call] ").unwrap();
                self.print_bound_name(p, *name);
                arguments.clone()
            }
            Expression::Conditional {
                condition,
                then_branch,
                else_branch,
            } => {
                write!(p, "[conditional]").unwrap();
                vec![*condition, *then_branch, *else_branch]
            }
            Expression::Block {
                statements,
                final_expression,
            } => {
                write!(p, "[block]").unwrap();
                let mut children = statements.clone();
                children.push(*final_expression);
                children
            }
            Expression::Loop { body } => {
                write!(p, "[loop]").unwrap();
                vec![*body]
            }
            Expression::Break => {
                write!(p, "[break]").unwrap();
                vec![]
            }
            Expression::Continue => {
                write!(p, "[continue]").unwrap();
                vec![]
            }
        };

        if let Some((module, function_source)) = self.spans {
            let tree = function_source.expressions.get(id);
            if let Some(span) = module.span_of(*tree) {
                write!(p, " @{:?}", span.inner).unwrap();
            }
        }

        self.print_expression_children(p, &children);
    }

    fn print_expression_children(&self, p: &mut Printer, children: &[ExpressionId]) {
        if children.is_empty() {
            return;
        }

        p.indented(|p| {
            for &child in children {
                p.newline();
                self.print_expression(p, child);
            }
        });
    }

    fn print_binding_name(&self, p: &mut Printer, id: BindingNameId) {
        let name = &self.function.binding_names.get(id).name;
        write!(p, "%{} {name:?}", id.index()).unwrap();
    }

    fn print_bound_name(&self, p: &mut Printer, id: BoundNameId) {
        let name = &self.function.bound_names.get(id).name;
        write!(p, "${} {name:?}", id.index()).unwrap();
    }
}
