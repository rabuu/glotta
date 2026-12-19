use crate::cor::sema::error::SemanticError;
use crate::cor::{
    BindingNameId, BodyId, BodyRef, BoundNameId, Expression, ExpressionId, Function, FunctionId,
    Program,
};
use crate::util::arena::{TotalMap, TotalMapFillBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedName {
    Function(FunctionId),
    LocalBinding(BindingNameId),
}

pub type NameMap = TotalMap<BodyId, BodyNameMap>;
pub type BodyNameMap = TotalMap<BoundNameId, Option<ResolvedName>>;

pub fn resolve_names(program: &Program) -> (NameMap, Vec<SemanticError>) {
    NameResolver::new(program).run()
}

type Scope = Vec<(String, ResolvedName)>;

struct NameResolver<'cor> {
    program: &'cor Program,
    body_name_maps: TotalMapFillBuilder<BodyId, BodyNameMap>,
    errors: Vec<SemanticError>,
}

impl<'cor> NameResolver<'cor> {
    pub fn new(program: &'cor Program) -> Self {
        Self {
            program,
            body_name_maps: TotalMapFillBuilder::new(&program.bodies),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (NameMap, Vec<SemanticError>) {
        self.resolve_program();

        let Self {
            program: _,
            body_name_maps,
            errors,
        } = self;

        let name_map = body_name_maps.build().expect("every body was resolved");

        (name_map, errors)
    }

    fn resolve_program(&mut self) {
        let item_scope = self.collect_item_scope();

        for function in self.program.functions.iter() {
            let body = self.program.body(function.body);

            let function_scope = self.collect_function_scope(function);
            let initial_scopes = vec![item_scope.clone(), function_scope];

            let (body_name_map, mut errs) = BodyNameResolver::new(body, initial_scopes).run();

            self.body_name_maps.fill(body.id, body_name_map);
            self.errors.append(&mut errs);
        }
    }

    fn collect_item_scope(&mut self) -> Scope {
        let functions = &self.program.functions;
        let mut function_names: Vec<(String, FunctionId)> = Vec::new();

        for (function_id, function) in functions.iter_with_ids() {
            if function_names
                .iter()
                .find(|(name, _)| function.name.as_str() == name)
                .is_some()
            {
                self.errors.push(SemanticError::DuplicateFunction {
                    name: function.name.clone(),
                    span: self.program.source_map.functions.get(function_id).name,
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

    fn collect_function_scope(&mut self, function: &Function) -> Scope {
        let body = self.program.body(function.body);

        let mut function_scope: Scope = Vec::with_capacity(function.parameters.len());

        for parameter_id in &function.parameters {
            let parameter_name = body.binding_name(*parameter_id).name.clone();

            if function_scope
                .iter()
                .find(|(name, _)| parameter_name == *name)
                .is_some()
            {
                self.errors.push(SemanticError::DuplicateParameter {
                    name: parameter_name,
                    span: body.binding_name_span(*parameter_id),
                });
            } else {
                let resolved = ResolvedName::LocalBinding(*parameter_id);
                function_scope.push((parameter_name, resolved))
            }
        }

        function_scope
    }
}

struct BodyNameResolver<'cor> {
    body: BodyRef<'cor>,
    scopes: Vec<Scope>,
    name_bindings: TotalMapFillBuilder<BoundNameId, Option<ResolvedName>>,
    errors: Vec<SemanticError>,
}

impl<'cor> BodyNameResolver<'cor> {
    pub fn new(body: BodyRef<'cor>, initial_scopes: Vec<Scope>) -> Self {
        Self {
            body,
            scopes: initial_scopes,
            name_bindings: TotalMapFillBuilder::new(&body.body.bound_names),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (BodyNameMap, Vec<SemanticError>) {
        self.resolve_expression_in_new_scope(self.body.body.root);

        let function_name_map = self
            .name_bindings
            .build()
            .expect("every bound name was resolved");

        (function_name_map, self.errors)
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
                self.name_bindings.fill(bound_name_id, Some(*resolved_name));
            }
            None => {
                self.name_bindings.fill(bound_name_id, None);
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
