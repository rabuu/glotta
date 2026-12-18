use crate::cor::sema::error::SemanticError;
use crate::cor::{Expression, ExpressionId, Function, FunctionId, Program};
use crate::util::arena::{PartialMap, PartialMapBuilder, TotalMap, TotalMapFillBuilder};
use crate::util::span::Span;

pub type LoopLabelMap = TotalMap<FunctionId, FunctionLoopLabelMap>;
pub type FunctionLoopLabelMap = PartialMap<ExpressionId, ExpressionId>;

pub fn label_loops(program: &Program) -> (LoopLabelMap, Vec<SemanticError>) {
    LoopLabeler::new(program).run()
}

struct LoopLabeler<'src, 'cor> {
    program: &'cor Program<'src>,
    function_loop_label_maps: TotalMapFillBuilder<FunctionId, FunctionLoopLabelMap>,
    errors: Vec<SemanticError>,
}

impl<'src, 'cor> LoopLabeler<'src, 'cor> {
    pub fn new(program: &'cor Program<'src>) -> Self {
        Self {
            program,
            function_loop_label_maps: TotalMapFillBuilder::new(&program.functions),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (LoopLabelMap, Vec<SemanticError>) {
        self.label_program();

        let Self {
            program: _,
            function_loop_label_maps,
            errors,
        } = self;

        let loop_label_map = function_loop_label_maps
            .build()
            .expect("every function was labeled");

        (loop_label_map, errors)
    }

    fn label_program(&mut self) {
        for (function_id, function) in self.program.functions.iter_with_ids() {
            let (function_loop_label_map, mut errs) =
                FunctionLoopLabeler::new(self.program, function_id, function).run();

            self.function_loop_label_maps
                .fill(function_id, function_loop_label_map);
            self.errors.append(&mut errs);
        }
    }
}

struct FunctionLoopLabeler<'src, 'cor> {
    program: &'cor Program<'src>,
    function_id: FunctionId,
    function: &'cor Function,
    current_label: Option<ExpressionId>,
    loop_labels: PartialMapBuilder<ExpressionId, ExpressionId>,
    errors: Vec<SemanticError>,
}

impl<'src, 'cor> FunctionLoopLabeler<'src, 'cor> {
    pub fn new(
        program: &'cor Program<'src>,
        function_id: FunctionId,
        function: &'cor Function,
    ) -> Self {
        Self {
            program,
            function_id,
            function,
            current_label: None,
            loop_labels: PartialMapBuilder::new(),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (FunctionLoopLabelMap, Vec<SemanticError>) {
        self.label_expression(self.function.body);
        let function_loop_label_map = self.loop_labels.build();
        (function_loop_label_map, self.errors)
    }

    fn label_expression(&mut self, expression_id: ExpressionId) {
        let expression = self.function.expressions.get(expression_id);
        match expression {
            Expression::IntegerLiteral(_) => (),
            Expression::Name(_) => (),
            Expression::LocalBinding {
                name: _,
                initializer,
            } => self.label_expression(*initializer),
            Expression::Assignment { lhs, rhs } => {
                self.label_expression(*lhs);
                self.label_expression(*rhs);
            }
            Expression::BuiltinCall {
                operator: _,
                arguments,
            } => self.label_expressions(arguments),
            Expression::FunctionCall { name: _, arguments } => self.label_expressions(arguments),
            Expression::Conditional {
                condition,
                then_branch,
                else_branch,
            } => {
                self.label_expression(*condition);
                self.label_expression(*then_branch);
                self.label_expression(*else_branch);
            }
            Expression::Block {
                statements,
                final_expression,
            } => {
                self.label_expressions(statements);
                self.label_expression(*final_expression);
            }
            Expression::Loop { body } => self.label_loop(expression_id, *body),
            Expression::Break => self.label_break(expression_id),
            Expression::Continue => self.label_continue(expression_id),
        }
    }

    fn label_expressions(&mut self, expressions: &[ExpressionId]) {
        for expression in expressions {
            self.label_expression(*expression);
        }
    }

    fn label_loop(&mut self, loop_id: ExpressionId, body: ExpressionId) {
        let previous_label = self.current_label;
        self.current_label = Some(loop_id);
        self.label_expression(body);
        self.current_label = previous_label;
    }

    fn label_break(&mut self, break_id: ExpressionId) {
        match self.current_label {
            Some(loop_label) => {
                let prev = self.loop_labels.insert(break_id, loop_label);
                debug_assert!(prev.is_none(), "every break is visited exactly once")
            }
            None => self.errors.push(SemanticError::OrphanedBreak {
                span: self.expression_span(break_id),
            }),
        }
    }

    fn label_continue(&mut self, continue_id: ExpressionId) {
        match self.current_label {
            Some(loop_label) => {
                let prev = self.loop_labels.insert(continue_id, loop_label);
                debug_assert!(prev.is_none(), "every break is visited exactly once")
            }
            None => self.errors.push(SemanticError::OrphanedContinue {
                span: self.expression_span(continue_id),
            }),
        }
    }

    fn expression_span(&self, expression_id: ExpressionId) -> Option<Span> {
        let function_source_map = self.program.source_map.functions.get(self.function_id);
        let tree = function_source_map.expressions.get(expression_id);
        self.program.cst.span_of(*tree)
    }
}
