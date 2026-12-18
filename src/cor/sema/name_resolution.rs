use crate::cor::sema::error::SemanticError;
use crate::cor::{
    BindingNameId, BoundNameId, Expression, ExpressionId, Function, FunctionId, Program,
};
use crate::util::arena::{TotalMap, TotalMapBuilder};
use crate::util::span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedName {
    Function(FunctionId),
    LocalBinding(BindingNameId),
}

#[derive(Debug)]
pub struct NameMap {
    pub functions: TotalMap<FunctionId, FunctionNameMap>,
}

#[derive(Debug)]
pub struct FunctionNameMap {
    pub bound_names: TotalMap<BoundNameId, Option<ResolvedName>>,
}

pub fn resolve_names(program: &Program) -> (NameMap, Vec<SemanticError>) {
    NameResolver::new(program).run()
}

type Scope = Vec<(String, ResolvedName)>;

struct NameResolver<'src, 'cor> {
    program: &'cor Program<'src>,
    function_name_maps: TotalMapBuilder<FunctionId, FunctionNameMap>,
    errors: Vec<SemanticError>,
}

impl<'src, 'cor> NameResolver<'src, 'cor> {
    pub fn new(program: &'cor Program<'src>) -> Self {
        Self {
            program,
            function_name_maps: TotalMapBuilder::new(),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (NameMap, Vec<SemanticError>) {
        self.resolve_program();

        let Self {
            program,
            function_name_maps,
            errors,
        } = self;

        debug_assert_eq!(function_name_maps.len(), program.functions.len());

        let name_map = NameMap {
            functions: function_name_maps.build(),
        };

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

            self.function_name_maps.push(function_name_map);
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
                    span: self.program.function_span(function_id),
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

struct FunctionNameResolver<'src, 'cor> {
    program: &'cor Program<'src>,
    function_id: FunctionId,
    function: &'cor Function,
    scopes: Vec<Scope>,
    name_bindings: TotalMapBuilder<BoundNameId, Option<ResolvedName>>,
    errors: Vec<SemanticError>,
}

impl<'src, 'cor> FunctionNameResolver<'src, 'cor> {
    pub fn new(
        program: &'cor Program<'src>,
        function_id: FunctionId,
        function: &'cor Function,
        global_scope: Scope,
    ) -> Self {
        Self {
            program,
            function_id,
            function,
            scopes: vec![global_scope],
            name_bindings: TotalMapBuilder::new(),
            errors: Vec::new(),
        }
    }

    pub fn run(mut self) -> (FunctionNameMap, Vec<SemanticError>) {
        self.resolve_function();

        debug_assert_eq!(self.name_bindings.len(), self.function.bound_names.len());

        let function_name_map = FunctionNameMap {
            bound_names: self.name_bindings.build(),
        };

        (function_name_map, self.errors)
    }

    fn resolve_function(&mut self) {
        let Function {
            name: _,
            binding_names,
            bound_names: _,
            expressions: _,
            parameters,
            body,
        } = self.function;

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

        self.resolve_expression(*body);

        self.scopes.pop().expect("function scope");
    }

    fn resolve_expression(&mut self, expression: ExpressionId) {
        let expression = self.function.expressions.get(expression);
        match expression {
            Expression::IntegerLiteral(_) => (),
            Expression::Name(bound_name_id) => self.resolve_bound_name(*bound_name_id),
            Expression::LocalBinding { name, initializer } => {
                self.resolve_local_binding(*name, *initializer)
            }
            Expression::Assignment { lhs, rhs } => {
                self.resolve_expression(*lhs);
                self.resolve_expression(*rhs);
            }
            Expression::BuiltinCall {
                operator: _,
                arguments,
            } => self.resolve_expressions(arguments),
            Expression::FunctionCall { name, arguments } => {
                self.resolve_bound_name(*name);
                self.resolve_expressions(arguments)
            }
            Expression::Conditional {
                condition,
                then_branch,
                else_branch,
            } => {
                self.resolve_expression(*condition);
                self.resolve_expression(*then_branch);
                self.resolve_expression(*else_branch);
            }
            Expression::Block {
                statements,
                final_expression,
            } => self.resolve_block(statements, *final_expression),
            Expression::Loop { body } => self.resolve_expression(*body),
            Expression::Break => (),
            Expression::Continue => (),
        }
    }

    fn resolve_expressions(&mut self, expressions: &[ExpressionId]) {
        for expression in expressions {
            self.resolve_expression(*expression);
        }
    }

    fn resolve_bound_name(&mut self, bound_name_id: BoundNameId) {
        let bound_name = &self.function.bound_names.get(bound_name_id).name;

        match self
            .scopes
            .iter()
            .rev()
            .find_map(|scope| scope.iter().rfind(|(name, _)| bound_name == name))
        {
            Some((_, resolved_name)) => {
                self.name_bindings.push(Some(*resolved_name));
            }
            None => {
                self.name_bindings.push(None);
                self.errors.push(SemanticError::NameNotBound {
                    name: bound_name.clone(),
                    span: self.bound_name_span(bound_name_id),
                })
            }
        }
    }

    fn resolve_local_binding(&mut self, binding_name_id: BindingNameId, initializer: ExpressionId) {
        let binding_name = &self.function.binding_names.get(binding_name_id).name;

        self.scopes
            .last_mut()
            .expect("there must be at least one scope")
            .push((
                binding_name.clone(),
                ResolvedName::LocalBinding(binding_name_id),
            ));

        self.resolve_expression(initializer);
    }

    fn resolve_block(&mut self, statements: &[ExpressionId], final_expression: ExpressionId) {
        self.scopes.push(Vec::new());
        self.resolve_expressions(statements);
        self.resolve_expression(final_expression);
        self.scopes.pop().expect("block scope");
    }

    fn binding_name_span(&self, binding_name_id: BindingNameId) -> Option<Span> {
        self.program
            .binding_name_span(self.function_id, binding_name_id)
    }

    fn bound_name_span(&self, bound_name_id: BoundNameId) -> Option<Span> {
        self.program
            .bound_name_span(self.function_id, bound_name_id)
    }
}
