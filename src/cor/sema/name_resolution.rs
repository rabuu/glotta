use crate::cor::sema::error::SemanticError;
use crate::cor::{BindingNameId, BoundNameId, Function, FunctionId, Program};
use crate::util::arena::{TotalMap, TotalMapBuilder};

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
    dbg!(NameResolver::new(program).run())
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
            program: _,
            function_name_maps: name_map_builder,
            errors,
        } = self;

        let name_map = NameMap {
            functions: name_map_builder.build(),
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
                    span: self
                        .program
                        .binding_name_span(self.function_id, *parameter_id),
                });
            } else {
                let resolved = ResolvedName::LocalBinding(*parameter_id);
                function_scope.push((parameter_name, resolved))
            }
        }

        self.scopes.push(function_scope);

        self.resolve_expression(body);

        self.scopes.pop().expect("function scope");
    }
}

// fn resolve_expression(&mut self, expression: &mut cor::Expression) -> Result<()> {
//     match expression {
//         cor::Expression::Constant(_) => Ok(()),
//         cor::Expression::Variable(variable) => self.resolve_variable(variable),
//         cor::Expression::Declaration(declaration) => self.resolve_declaration(declaration),
//         cor::Expression::Assignment(assignment) => self.resolve_assignment(assignment),
//         cor::Expression::BuiltinCall(call) => self.resolve_builtin_call(call),
//         cor::Expression::FunctionCall(call) => self.resolve_function_call(call),
//         cor::Expression::Conditional(conditional) => self.resolve_conditional(conditional),
//         cor::Expression::Block(block) => self.resolve_block(block),
//         cor::Expression::Loop(loop_expr) => self.resolve_loop(loop_expr),
//         cor::Expression::Break(cor::Break { id: _, span: _ }) => Ok(()),
//         cor::Expression::Continue(_) => Ok(()),
//     }
// }
//
// fn resolve_variable(&mut self, variable: &mut cor::Variable) -> Result<()> {
//     let cor::Variable { name } = variable;
//     self.resolve_name(name)
// }
//
// fn resolve_declaration(&mut self, declaration: &mut cor::Declaration) -> Result<()> {
//     let cor::Declaration {
//         variable,
//         initializer,
//         span: _,
//     } = declaration;
//     let cor::Variable { name: variable } = variable;
//     let cor::Name {
//         identifier: variable,
//         id,
//         span: _,
//     } = variable;
//
//     self.resolve_expression(initializer)?;
//
//     *id = self.fresh_id();
//
//     self.scopes
//         .last_mut()
//         .expect("there must always be at least one scope")
//         .insert(variable.to_string(), *id);
//
//     Ok(())
// }
//
// fn resolve_assignment(&mut self, assignment: &mut cor::Assignment) -> Result<()> {
//     let cor::Assignment { lhs, rhs, span: _ } = assignment;
//
//     self.resolve_expression(&mut *lhs)?;
//     self.resolve_expression(&mut *rhs)?;
//
//     Ok(())
// }
//
// fn resolve_builtin_call(&mut self, builtin_call: &mut cor::BuiltinCall) -> Result<()> {
//     let cor::BuiltinCall {
//         operator: _,
//         arguments,
//         span: _,
//     } = builtin_call;
//
//     self.resolve_arguments(arguments)?;
//
//     Ok(())
// }
//
// fn resolve_function_call(&mut self, function_call: &mut cor::FunctionCall) -> Result<()> {
//     let cor::FunctionCall {
//         function_name,
//         arguments,
//         span: _,
//     } = function_call;
//
//     self.resolve_name(function_name)?;
//     self.resolve_arguments(arguments)?;
//
//     Ok(())
// }
//
// fn resolve_arguments(&mut self, arguments: &mut cor::ArgumentList) -> Result<()> {
//     let cor::ArgumentList { arguments, span: _ } = arguments;
//
//     for argument in arguments {
//         self.resolve_expression(argument)?;
//     }
//
//     Ok(())
// }
//
// fn resolve_conditional(&mut self, conditional: &mut cor::Conditional) -> Result<()> {
//     let cor::Conditional {
//         condition,
//         then_branch,
//         else_branch,
//         span: _,
//     } = conditional;
//
//     self.resolve_expression(condition)?;
//     self.resolve_expression(then_branch)?;
//     self.resolve_expression(else_branch)?;
//
//     Ok(())
// }
//
// fn resolve_block(&mut self, block: &mut cor::Block) -> Result<()> {
//     let cor::Block {
//         statements,
//         final_expression,
//         span: _,
//     } = block;
//
//     self.scopes.push(HashMap::new());
//
//     for statement in statements {
//         self.resolve_expression(statement)?;
//     }
//     self.resolve_expression(final_expression)?;
//
//     self.scopes.pop();
//
//     Ok(())
// }
//
// fn resolve_loop(&mut self, loop_expr: &mut cor::Loop) -> Result<()> {
//     let cor::Loop {
//         id: _,
//         body,
//         span: _,
//     } = loop_expr;
//
//     self.resolve_expression(body)
// }
//
// fn resolve_name(&self, name: &mut cor::Name) -> Result<()> {
//     let cor::Name {
//         id,
//         identifier,
//         span,
//     } = name;
//
//     match self
//         .scopes
//         .iter()
//         .rev()
//         .find_map(|scope| scope.get(identifier).copied())
//     {
//         Some(lookup) => {
//             *id = lookup;
//             Ok(())
//         }
//         None => Err(ElaborationError::NameNotBound {
//             name: identifier.clone(),
//             span: *span,
//         }),
//     }
// }
//
// fn fresh_id(&mut self) -> Id {
//     let id = self.fresh;
//     self.fresh += 1;
//     id
// }
