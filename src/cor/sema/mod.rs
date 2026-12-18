use crate::cor::Program;
use crate::cor::sema::error::SemanticError;
use crate::cor::sema::loop_labeling::{LoopLabelMap, label_loops};
use crate::cor::sema::name_resolution::{NameMap, resolve_names};

pub mod error;
pub mod loop_labeling;
pub mod name_resolution;
// pub mod typechecking;

#[derive(Debug)]
pub struct Analysis {
    pub name_map: NameMap,
    pub loop_label_map: LoopLabelMap,
}

pub fn analyze(cor: &Program) -> (Analysis, Vec<SemanticError>) {
    let mut errors = Vec::new();

    let (name_map, mut errs) = resolve_names(cor);
    errors.append(&mut errs);

    let (loop_label_map, mut errs) = label_loops(cor);
    errors.append(&mut errs);

    let analysis = Analysis {
        name_map,
        loop_label_map,
    };

    (analysis, errors)
}
