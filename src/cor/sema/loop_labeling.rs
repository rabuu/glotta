use crate::cor::sema::error::SemanticError;
use crate::cor::{BodyRef, Expression, ExpressionId};
use crate::util::arena::{PartialMap, PartialMapBuilder};

pub type BodyLoopLabelMap = PartialMap<ExpressionId, ExpressionId>;

/// Label all `break` and `continue` expressions of a body with their loop.
pub fn label_body(body: BodyRef<'_>, errors: &mut Vec<SemanticError>) -> BodyLoopLabelMap {
    let (body_loop_label_map, mut errs) = BodyLoopLabeler::new(body).run();
    errors.append(&mut errs);
    body_loop_label_map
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
        self.label_expression(self.body.root());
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
                debug_assert!(prev.is_none(), "every continue is visited exactly once")
            }
            None => self.errors.push(SemanticError::OrphanedContinue {
                span: self.body.expression_span(continue_id),
            }),
        }
    }
}
