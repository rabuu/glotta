use crate::syntax::cst::TreeKind;

pub enum ParsingEvent {
    Open { kind: TreeKind },
    Close,
    Advance,
}
