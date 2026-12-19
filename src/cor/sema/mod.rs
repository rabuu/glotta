use crate::cor::sema::error::SemanticError;
use crate::cor::sema::loop_labeling::{LoopLabelMap, label_body};
use crate::cor::sema::name_resolution::{
    NameMap, ResolvedName, collect_function_scope, collect_item_scope, resolve_body,
};
use crate::cor::sema::typechecking::{Signature, TypeMap};
use crate::cor::{BindingNameId, BodyId, BoundNameId, ExpressionId, FunctionId, Program, Type};
use crate::util::arena::{TotalMap, TotalMapFillBuilder};

pub mod error;
pub mod loop_labeling;
pub mod name_resolution;
pub mod typechecking;

/// The results of the semantic analysis.
#[derive(Debug)]
pub struct Analysis {
    pub signatures: TotalMap<FunctionId, Signature>,
    pub bodies: TotalMap<BodyId, BodyAnalysis>,
}

/// The results of the semantic analysis for a single body.
#[derive(Debug)]
pub struct BodyAnalysis {
    pub names: NameMap,
    pub loop_labels: LoopLabelMap,
    pub types: TypeMap,
}

impl BodyAnalysis {
    /// What a bound name refers to, if it could be resolved.
    pub fn resolve(&self, id: BoundNameId) -> Option<ResolvedName> {
        *self.names.get(id)
    }

    /// The loop a `break` or `continue` expression belongs to, if it is enclosed by one.
    pub fn loop_of(&self, id: ExpressionId) -> Option<ExpressionId> {
        self.loop_labels.get(id).copied()
    }

    pub fn expression_type(&self, id: ExpressionId) -> Type {
        *self.types.expressions.get(id)
    }

    pub fn binding_type(&self, id: BindingNameId) -> Type {
        *self.types.bindings.get(id)
    }
}

pub fn analyze(program: &Program) -> (Analysis, Vec<SemanticError>) {
    let mut errors = Vec::new();

    let item_scope = collect_item_scope(program, &mut errors);

    let mut bodies = TotalMapFillBuilder::new(&program.bodies);

    for function in program.functions.iter() {
        let body = program.body(function.body);

        let function_scope = collect_function_scope(body, &function.parameters, &mut errors);
        let initial_scopes = vec![item_scope.clone(), function_scope];

        bodies.fill(
            body.id,
            BodyAnalysis {
                names: resolve_body(body, initial_scopes, &mut errors),
                loop_labels: label_body(body, &mut errors),
            },
        );
    }

    let bodies = bodies.build().expect("every body was analyzed");

    (Analysis { bodies }, errors)
}
