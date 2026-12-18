use crate::cor::{BindingNameId, BoundNameId, ExpressionId, FunctionId};
use crate::util::arena::TotalMap;
use crate::util::span::Span;

#[derive(Debug)]
pub struct SourceMap {
    pub functions: TotalMap<FunctionId, FunctionSourceMap>,
}

#[derive(Debug)]
pub struct FunctionSourceMap {
    pub function: Span,
    pub name: Span,
    pub binding_names: TotalMap<BindingNameId, Span>,
    pub bound_names: TotalMap<BoundNameId, Span>,
    pub expressions: TotalMap<ExpressionId, Span>,
}
