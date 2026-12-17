use crate::cor::Program;
use crate::cor::sema::error::SemanticError;
use crate::cor::sema::name_resolution::{NameMap, resolve_names};

pub mod error;
// pub mod loop_labeling;
pub mod name_resolution;
// pub mod typechecking;

pub fn analyze(cor: &Program) -> (NameMap, Vec<SemanticError>) {
    let mut errors = Vec::new();

    let (name_map, mut errs) = resolve_names(cor);
    errors.append(&mut errs);

    (name_map, errors)
}
