use crate::cor::sema::error::SemanticError;
use crate::cor::{BodyId, BodyRef, Expression, ExpressionId, Program};
use crate::util::arena::{PartialMap, PartialMapBuilder, TotalMap, TotalMapFillBuilder};

pub type LoopLabelMap = TotalMap<BodyId, BodyLoopLabelMap>;
pub type BodyLoopLabelMap = PartialMap<ExpressionId, ExpressionId>;

pub fn label_loops(program: &Program) -> (LoopLabelMap, Vec<SemanticError>) {
    LoopLabeler::new(program).run()
}

struct LoopLabeler<'cor> {
    program: &'cor Program,
    body_loop_label_maps: TotalMapFillBuilder<BodyId, BodyLoopLabelMap>,
    errors: Vec<SemanticError>,
}

impl<'cor> LoopLabeler<'cor> {
    pub fn new(program: &'cor Program) -> Self {
        Self {
            program,
            body_loop_label_maps: TotalMapFillBuilder::new(&program.bodies),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (LoopLabelMap, Vec<SemanticError>) {
        self.label_program();

        let Self {
            program: _,
            body_loop_label_maps,
            errors,
        } = self;

        let loop_label_map = body_loop_label_maps
            .build()
            .expect("every function was labeled");

        (loop_label_map, errors)
    }

    fn label_program(&mut self) {
        for function in self.program.functions.iter() {
            let body = self.program.body(function.body);

            let (body_loop_label_map, mut errs) = BodyLoopLabeler::new(body).run();

            self.body_loop_label_maps.fill(body.id, body_loop_label_map);
            self.errors.append(&mut errs);
        }
    }
}

struct BodyLoopLabeler<'cor> {
    body: BodyRef<'cor>,
    current_label: Option<ExpressionId>,
    loop_labels: PartialMapBuilder<ExpressionId, ExpressionId>,
    errors: Vec<SemanticError>,
}

impl<'cor> BodyLoopLabeler<'cor> {
    pub fn new(body: BodyRef<'cor>) -> Self {
        Self {
            body,
            current_label: None,
            loop_labels: PartialMapBuilder::new(),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (BodyLoopLabelMap, Vec<SemanticError>) {
        self.label_expression(self.body.body.root);
        let body_loop_label_map = self.loop_labels.build();
        (body_loop_label_map, self.errors)
    }

    fn label_expression(&mut self, expression_id: ExpressionId) {
        let expression = self.body.expression(expression_id);
        match expression {
            Expression::Loop { body } => self.label_loop(expression_id, *body),
            Expression::Break => self.label_break(expression_id),
            Expression::Continue => self.label_continue(expression_id),

            // congruence cases
            Expression::IntegerLiteral(_)
            | Expression::Name(_)
            | Expression::LocalBinding { .. }
            | Expression::Assignment { .. }
            | Expression::BuiltinCall { .. }
            | Expression::FunctionCall { .. }
            | Expression::Conditional { .. }
            | Expression::Block { .. } => expression
                .subexpressions()
                .for_each(|e| self.label_expression(e)),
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
                span: self.body.expression_span(break_id),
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
                span: self.body.expression_span(continue_id),
            }),
        }
    }
}
