use crate::cor::sema::error::SemanticError;
use crate::cor::{
    BindingNameId, Body, BoundNameId, Expression, ExpressionId, Function, FunctionId, Program,
};
use crate::util::arena::{TotalMap, TotalMapFillBuilder};
use crate::util::span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedName {
    Function(FunctionId),
    LocalBinding(BindingNameId),
}

pub type NameMap = TotalMap<FunctionId, FunctionNameMap>;
pub type FunctionNameMap = TotalMap<BoundNameId, Option<ResolvedName>>;

pub fn resolve_names(program: &Program) -> (NameMap, Vec<SemanticError>) {
    NameResolver::new(program).run()
}

type Scope = Vec<(String, ResolvedName)>;

struct NameResolver<'cor> {
    program: &'cor Program,
    function_name_maps: TotalMapFillBuilder<FunctionId, FunctionNameMap>,
    errors: Vec<SemanticError>,
}

impl<'cor> NameResolver<'cor> {
    pub fn new(program: &'cor Program) -> Self {
        Self {
            program,
            function_name_maps: TotalMapFillBuilder::new(&program.functions),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (NameMap, Vec<SemanticError>) {
        self.resolve_program();

        let Self {
            program: _,
            function_name_maps,
            errors,
        } = self;

        let name_map = function_name_maps
            .build()
            .expect("every function was resolved");

        (name_map, errors)
    }

    fn resolve_program(&mut self) {
        let global_scope = self.collect_global_scope();

        for (function_id, function) in self.program.functions.iter_with_ids() {
            let (function_name_map, mut errs) = FunctionNameResolver::new(
                self.program,
                function_id,
                function,
                global_scope.clone(),
            )
            .run();

            self.function_name_maps.fill(function_id, function_name_map);
            self.errors.append(&mut errs);
        }
    }

    fn collect_global_scope(&mut self) -> Scope {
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
                    span: self.program.source_map.functions.get(function_id).full,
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
}

struct FunctionNameResolver<'cor> {
    program: &'cor Program,
    function_id: FunctionId,
    function: &'cor Function,
    body: &'cor Body,
    scopes: Vec<Scope>,
    name_bindings: TotalMapFillBuilder<BoundNameId, Option<ResolvedName>>,
    errors: Vec<SemanticError>,
}

impl<'cor> FunctionNameResolver<'cor> {
    pub fn new(
        program: &'cor Program,
        function_id: FunctionId,
        function: &'cor Function,
        global_scope: Scope,
    ) -> Self {
        Self {
            program,
            function_id,
            function,
            body: program.bodies.get(function.body),
            scopes: vec![global_scope],
            name_bindings: TotalMapFillBuilder::new(&program.bodies.get(function.body).bound_names),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (FunctionNameMap, Vec<SemanticError>) {
        self.resolve_function();

        let function_name_map = self
            .name_bindings
            .build()
            .expect("every bound name was resolved");

        (function_name_map, self.errors)
    }

    fn resolve_function(&mut self) {
        let parameters = &self.function.parameters;
        let binding_names = &self.body.binding_names;
        let body = &self.body.root;

        let mut function_scope: Scope = Vec::with_capacity(parameters.len());
        for parameter_id in parameters {
            let parameter_name = binding_names.get(*parameter_id).name.clone();

            if function_scope
                .iter()
                .find(|(name, _)| parameter_name == *name)
                .is_some()
            {
                self.errors.push(SemanticError::DuplicateParameter {
                    name: parameter_name,
                    span: self.binding_name_span(*parameter_id),
                });
            } else {
                let resolved = ResolvedName::LocalBinding(*parameter_id);
                function_scope.push((parameter_name, resolved))
            }
        }

        self.scopes.push(function_scope);

        self.resolve_expression_in_new_scope(*body);

        self.scopes.pop().expect("function scope");
    }

    fn resolve_expression_in_new_scope(&mut self, expression_id: ExpressionId) {
        self.scopes.push(Vec::new());
        self.resolve_expression_in_current_scope(expression_id);
        self.scopes.pop().expect("expression scope");
    }

    fn resolve_expression_in_current_scope(&mut self, expression_id: ExpressionId) {
        let expression = self.body.expressions.get(expression_id);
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
        let bound_name = &self.body.bound_names.get(bound_name_id).name;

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
                    span: self.bound_name_span(bound_name_id),
                })
            }
        }
    }

    fn resolve_local_binding(&mut self, binding_name_id: BindingNameId, initializer: ExpressionId) {
        let binding_name = &self.body.binding_names.get(binding_name_id).name;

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

    fn binding_name_span(&self, binding_name_id: BindingNameId) -> Span {
        *self
            .program
            .source_map
            .bodies
            .get(self.function.body)
            .binding_names
            .get(binding_name_id)
    }

    fn bound_name_span(&self, bound_name_id: BoundNameId) -> Span {
        *self
            .program
            .source_map
            .bodies
            .get(self.function.body)
            .bound_names
            .get(bound_name_id)
    }
}
