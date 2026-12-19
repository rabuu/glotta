use std::fmt::Write;

use crate::cor::sema::Analysis;
use crate::cor::sema::loop_labeling::{FunctionLoopLabelMap, LoopLabelMap};
use crate::cor::sema::name_resolution::{BodyNameMap, NameMap, ResolvedName};
use crate::cor::{
    BindingNameId, Body, BoundNameId, Expression, ExpressionId, Function, FunctionId, Program,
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
    name_map: Option<&'cor NameMap>,
    loop_label_map: Option<&'cor LoopLabelMap>,
}

impl<'cor> PrettyPrinter<'cor> {
    pub fn new(program: &'cor Program) -> Self {
        Self {
            program,
            indent_width: 2,
            expression_ids: false,
            spans: false,
            name_map: None,
            loop_label_map: None,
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

    pub fn with_name_map(mut self, name_map: &'cor NameMap) -> Self {
        self.name_map = Some(name_map);
        self
    }

    pub fn with_loop_label_map(mut self, loop_label_map: &'cor LoopLabelMap) -> Self {
        self.loop_label_map = Some(loop_label_map);
        self.expression_ids = true;
        self
    }

    pub fn with_analysis(self, analysis: &'cor Analysis) -> Self {
        let Analysis {
            name_map,
            loop_label_map,
        } = analysis;

        self.with_name_map(name_map)
            .with_loop_label_map(loop_label_map)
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
                        program: self.program,
                        function_id: id,
                        function,
                        body: self.program.bodies.get(function.body),
                        expression_ids: self.expression_ids,
                        spans: self.spans.then_some(id),
                        name_map: self.name_map.map(|name_map| name_map.get(body.id)),
                        loop_label_map: self
                            .loop_label_map
                            .map(|loop_label_map| loop_label_map.get(id)),
                    }
                    .print(p);
                }
            });
        }

        printer.finish()
    }
}

struct FunctionPrinter<'cor> {
    program: &'cor Program,
    function_id: FunctionId,
    function: &'cor Function,
    body: &'cor Body,
    expression_ids: bool,
    spans: Option<FunctionId>,
    name_map: Option<&'cor BodyNameMap>,
    loop_label_map: Option<&'cor FunctionLoopLabelMap>,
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
                self.print_expression(p, self.body.root);
            });
        });
    }

    fn print_expression(&self, p: &mut Printer, id: ExpressionId) {
        if self.expression_ids {
            write!(p, "e{} ", id.index()).unwrap();
        }

        let expression = self.body.expressions.get(id);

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

        if self.spans.is_some() {
            let span = self
                .program
                .source_map
                .bodies
                .get(self.function.body)
                .expressions
                .get(id);
            write!(p, " @{span:?}").unwrap();
        }

        if let Some(loop_label_map) = self.loop_label_map
            && let Some(label) = loop_label_map.get(id)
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
        let name = &self.body.binding_names.get(id).name;
        write!(p, "%{} {name:?}", id.index()).unwrap();
    }

    fn print_bound_name(&self, p: &mut Printer, id: BoundNameId) {
        let name = &self.body.bound_names.get(id).name;
        write!(p, "${} {name:?}", id.index()).unwrap();

        if let Some(name_map) = self.name_map {
            match name_map.get(id) {
                Some(ResolvedName::Function(fid)) => write!(p, " -> #{}", fid.index()).unwrap(),
                Some(ResolvedName::LocalBinding(nid)) => write!(p, " -> %{}", nid.index()).unwrap(),
                None => write!(p, " -> UNRESOLVED").unwrap(),
            }
        }
    }
}
