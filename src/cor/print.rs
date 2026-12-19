use std::fmt::Write;

use crate::cor::sema::name_resolution::ResolvedName;
use crate::cor::sema::{Analysis, BodyAnalysis};
use crate::cor::{
    BindingNameId, BodyRef, BoundNameId, Expression, ExpressionId, Function, FunctionId, Program,
};
use crate::util::arena::ArenaId;
use crate::util::printer::Printer;

impl Program {
    pub fn pretty_printer<'cor>(&'cor self) -> PrettyPrinter<'cor> {
        PrettyPrinter::new(self)
    }
}

pub struct PrettyPrinter<'cor> {
    program: &'cor Program,
    indent_width: usize,
    expression_ids: bool,
    spans: bool,
    analysis: Option<&'cor Analysis>,
}

impl<'cor> PrettyPrinter<'cor> {
    pub fn new(program: &'cor Program) -> Self {
        Self {
            program,
            indent_width: 2,
            expression_ids: false,
            spans: false,
            analysis: None,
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

    pub fn show_spans(mut self, show: bool) -> Self {
        self.spans = show;
        self
    }

    /// Annotate the output with the results of the analysis.
    pub fn with_analysis(mut self, analysis: &'cor Analysis) -> Self {
        self.analysis = Some(analysis);
        self.expression_ids = true;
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

                    let body = self.program.body(function.body);

                    FunctionPrinter {
                        function_id: id,
                        function,
                        body,
                        expression_ids: self.expression_ids,
                        spans: self.spans,
                        analysis: self.analysis.map(|analysis| analysis.bodies.get(body.id)),
                    }
                    .print(p);
                }
            });
        }

        printer.finish()
    }
}

struct FunctionPrinter<'cor> {
    function_id: FunctionId,
    function: &'cor Function,
    body: BodyRef<'cor>,
    expression_ids: bool,
    spans: bool,
    analysis: Option<&'cor BodyAnalysis>,
}

impl FunctionPrinter<'_> {
    fn print(&self, p: &mut Printer) {
        write!(
            p,
            "[function] #{} {:?}",
            self.function_id.index(),
            self.function.name
        )
        .unwrap();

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
                self.print_expression(p, self.body.root());
            });
        });
    }

    fn print_expression(&self, p: &mut Printer, id: ExpressionId) {
        if self.expression_ids {
            write!(p, "e{} ", id.index()).unwrap();
        }

        let expression = self.body.expression(id);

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

        if self.spans {
            let span = self.body.expression_span(id);
            write!(p, " @{span:?}").unwrap();
        }

        if let Some(analysis) = self.analysis
            && let Some(label) = analysis.loop_of(id)
        {
            write!(p, " ==> loop e{}", label.index()).unwrap()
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
        let name = &self.body.binding_name(id).name;
        write!(p, "%{} {name:?}", id.index()).unwrap();
    }

    fn print_bound_name(&self, p: &mut Printer, id: BoundNameId) {
        let name = &self.body.bound_name(id).name;
        write!(p, "${} {name:?}", id.index()).unwrap();

        if let Some(analysis) = self.analysis {
            match analysis.resolve(id) {
                Some(ResolvedName::Function(fid)) => write!(p, " -> #{}", fid.index()).unwrap(),
                Some(ResolvedName::LocalBinding(nid)) => write!(p, " -> %{}", nid.index()).unwrap(),
                None => write!(p, " -> UNRESOLVED").unwrap(),
            }
        }
    }
}
