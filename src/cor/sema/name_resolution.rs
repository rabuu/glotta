use crate::cor::sema::error::SemanticError;
use crate::cor::{
    BindingNameId, BodyRef, BoundNameId, Expression, ExpressionId, FunctionId, Program,
};
use crate::util::arena::{TotalMap, TotalMapFillBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedName {
    Function(FunctionId),
    LocalBinding(BindingNameId),
}

pub type NameMap = TotalMap<BoundNameId, Option<ResolvedName>>;

pub type Scope = Vec<(String, ResolvedName)>;

/// Collect the names of all items of the program, reporting duplicates.
pub fn collect_item_scope(program: &Program, errors: &mut Vec<SemanticError>) -> Scope {
    let mut function_names: Vec<(String, FunctionId)> = Vec::new();

    for (function_id, function) in program.functions.iter_with_ids() {
        if function_names
            .iter()
            .any(|(name, _)| function.name.as_str() == name)
        {
            errors.push(SemanticError::DuplicateFunction {
                name: function.name.clone(),
                span: program.source_map.functions.get(function_id).name,
            });
        } else {
            function_names.push((function.name.clone(), function_id));
        }
    }

    function_names
        .into_iter()
        .map(|(name, id)| (name, ResolvedName::Function(id)))
        .collect()
}

/// Collect the parameters of a function, reporting duplicates.
pub fn collect_function_scope(
    body: BodyRef<'_>,
    parameters: &[BindingNameId],
    errors: &mut Vec<SemanticError>,
) -> Scope {
    let mut function_scope: Scope = Vec::with_capacity(parameters.len());

    for &parameter_id in parameters {
        let parameter_name = body.binding_name(parameter_id).name.clone();

        if function_scope
            .iter()
            .any(|(name, _)| parameter_name == *name)
        {
            errors.push(SemanticError::DuplicateParameter {
                name: parameter_name,
                span: body.binding_name_span(parameter_id),
            });
        } else {
            let resolved = ResolvedName::LocalBinding(parameter_id);
            function_scope.push((parameter_name, resolved))
        }
    }

    function_scope
}

/// Resolve all names of a body, starting with the given scopes (outermost first).
pub fn resolve_body(
    body: BodyRef<'_>,
    initial_scopes: Vec<Scope>,
    errors: &mut Vec<SemanticError>,
) -> NameMap {
    let (name_map, mut errs) = BodyNameResolver::new(body, initial_scopes).run();
    errors.append(&mut errs);
    name_map
}

struct BodyNameResolver<'cor> {
    body: BodyRef<'cor>,
    scopes: Vec<Scope>,
    name_map_builder: TotalMapFillBuilder<BoundNameId, Option<ResolvedName>>,
    errors: Vec<SemanticError>,
}

impl<'cor> BodyNameResolver<'cor> {
    pub fn new(body: BodyRef<'cor>, initial_scopes: Vec<Scope>) -> Self {
        Self {
            body,
            scopes: initial_scopes,
            name_map_builder: TotalMapFillBuilder::new(&body.body.bound_names),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (NameMap, Vec<SemanticError>) {
        self.resolve_expression_in_new_scope(self.body.root());

        let name_map = self
            .name_map_builder
            .build()
            .expect("every bound name was resolved");

        (name_map, self.errors)
    }

    fn resolve_expression_in_new_scope(&mut self, expression_id: ExpressionId) {
        self.scopes.push(Vec::new());
        self.resolve_expression_in_current_scope(expression_id);
        self.scopes.pop().expect("expression scope");
    }

    fn resolve_expression_in_current_scope(&mut self, expression_id: ExpressionId) {
        let expression = self.body.expression(expression_id);
        match expression {
            Expression::Name(bound_name_id) => self.resolve_bound_name(*bound_name_id),
            Expression::LocalBinding { name, initializer } => {
                self.resolve_local_binding(*name, *initializer)
            }
            Expression::FunctionCall { name, arguments } => {
                self.resolve_function_call(*name, arguments);
            }
            Expression::Block {
                statements,
                final_expression,
            } => self.resolve_block(statements, *final_expression),

            // congruence cases
            Expression::IntegerLiteral(_)
            | Expression::Assignment { .. }
            | Expression::BuiltinCall { .. }
            | Expression::Conditional { .. }
            | Expression::Loop { .. }
            | Expression::Break
            | Expression::Continue => expression
                .subexpressions()
                .for_each(|e| self.resolve_expression_in_new_scope(e)),
        }
    }

    fn resolve_bound_name(&mut self, bound_name_id: BoundNameId) {
        let bound_name = &self.body.bound_name(bound_name_id).name;

        match self
            .scopes
            .iter()
            .rev()
            .find_map(|scope| scope.iter().rfind(|(name, _)| bound_name == name))
        {
            Some((_, resolved_name)) => {
                self.name_map_builder
                    .fill(bound_name_id, Some(*resolved_name));
            }
            None => {
                self.name_map_builder.fill(bound_name_id, None);
                self.errors.push(SemanticError::NameNotBound {
                    name: bound_name.clone(),
                    span: self.body.bound_name_span(bound_name_id),
                })
            }
        }
    }

    fn resolve_local_binding(&mut self, binding_name_id: BindingNameId, initializer: ExpressionId) {
        let binding_name = &self.body.binding_name(binding_name_id).name;

        self.resolve_expression_in_new_scope(initializer);

        self.scopes
            .last_mut()
            .expect("there must be at least one scope")
            .push((
                binding_name.clone(),
                ResolvedName::LocalBinding(binding_name_id),
            ));
    }

    fn resolve_function_call(&mut self, bound_name_id: BoundNameId, arguments: &[ExpressionId]) {
        self.resolve_bound_name(bound_name_id);
        arguments
            .iter()
            .for_each(|a| self.resolve_expression_in_new_scope(*a));
    }

    fn resolve_block(&mut self, statements: &[ExpressionId], final_expression: ExpressionId) {
        self.scopes.push(Vec::new());
        statements
            .iter()
            .for_each(|s| self.resolve_expression_in_current_scope(*s));
        self.resolve_expression_in_current_scope(final_expression);
        self.scopes.pop().expect("block scope");
    }
}
