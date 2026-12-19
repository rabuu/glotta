use crate::cor::{BindingNameId, BodyId, BoundNameId, ExpressionId, FunctionId};
use crate::util::arena::TotalMap;
use crate::util::span::Span;

#[derive(Debug)]
pub struct SourceMap {
    pub bodies: TotalMap<BodyId, BodySourceMap>,
    pub functions: TotalMap<FunctionId, FunctionSourceMap>,
}

#[derive(Debug)]
pub struct BodySourceMap {
    pub binding_names: TotalMap<BindingNameId, Span>,
    pub bound_names: TotalMap<BoundNameId, Span>,
    pub expressions: TotalMap<ExpressionId, Span>,
}

#[derive(Debug)]
pub struct FunctionSourceMap {
    pub full: Span,
    pub name: Span,
}
