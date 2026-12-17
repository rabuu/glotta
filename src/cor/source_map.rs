use crate::cor::{BindingNameId, BoundNameId, ExpressionId, FunctionId};
use crate::syntax::cst;
use crate::util::arena::TotalMap;

#[derive(Debug)]
pub struct SourceMap {
    pub functions: TotalMap<FunctionId, FunctionSourceMap>,
}

#[derive(Debug)]
pub struct FunctionSourceMap {
    pub function: cst::TreeId,
    pub name: cst::TreeId,
    pub binding_names: TotalMap<BindingNameId, cst::TreeId>,
    pub bound_names: TotalMap<BoundNameId, cst::TreeId>,
    pub expressions: TotalMap<ExpressionId, cst::TreeId>,
}
