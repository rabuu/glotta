use crate::syntax::cst::{self, Child, TreeId, TreeKind};
use crate::syntax::error::{ExpectedChild, FoundChild, SyntaxError};
use crate::syntax::token::{TokenId, TokenKind};
use crate::util::span::Span;

pub struct ChildrenCursor<'a, 'src, 'c> {
    module: &'a cst::Module<'src>,
    children: &'c [Child],
    position: usize,
}

impl<'a, 'src, 'c> ChildrenCursor<'a, 'src, 'c> {
    pub fn new(children: &'c [Child], module: &'a cst::Module<'src>) -> Self {
        Self {
            module,
            children,
            position: 0,
        }
    }

    /// Next meaningful child must be a tree of exactly `expected` kind.
    /// Always consumes the peeked child, matched or not.
    pub fn expect_tree(&mut self, expected_kind: TreeKind) -> Result<TreeId, SyntaxError> {
        let expected = ExpectedChild::Tree(expected_kind);
        let child = self.peek_first_meaningful_child();
        self.advance();
        match child {
            Some(Child::Tree(tree_id)) => {
                let tree_id = *tree_id;

                if self.module.trees.get(tree_id).kind == expected_kind {
                    return Ok(tree_id);
                }

                Err(SyntaxError::UnexpectedChild {
                    expected,
                    found: found_child(self.module, tree_id),
                    span: self.module.tree_span(tree_id),
                })
            }
            Some(Child::Token(token_id)) => {
                let token = self.module.tokens.get(*token_id);
                Err(SyntaxError::UnexpectedChild {
                    expected,
                    found: FoundChild::Token(token.kind),
                    span: Some(token.span),
                })
            }
            None => Err(SyntaxError::UnexpectedChild {
                expected,
                found: FoundChild::Nothing,
                span: None,
            }),
        }
    }

    /// Next meaningful child must be a token of exactly `expected` kind.
    /// Consumes it only on a match; on a mismatch the cursor is left exactly where it was.
    pub fn expect_token(&mut self, expected_kind: TokenKind) -> Result<TokenId, SyntaxError> {
        let expected = ExpectedChild::Token(expected_kind);
        let child = self.peek_first_meaningful_child();
        match child {
            Some(Child::Tree(tree_id)) => {
                let tree_id = *tree_id;
                Err(SyntaxError::UnexpectedChild {
                    expected,
                    found: found_child(self.module, tree_id),
                    span: self.module.tree_span(tree_id),
                })
            }
            Some(Child::Token(token_id)) => {
                let token = self.module.tokens.get(*token_id);

                if token.kind == expected_kind {
                    self.advance();
                    return Ok(*token_id);
                }

                Err(SyntaxError::UnexpectedChild {
                    expected,
                    found: FoundChild::Token(token.kind),
                    span: Some(token.span),
                })
            }
            None => Err(SyntaxError::UnexpectedChild {
                expected,
                found: FoundChild::Nothing,
                span: None,
            }),
        }
    }

    /// Next meaningful child must be *some* tree.
    /// Always consumes the peeked child, matched or not.
    pub fn next_tree(&mut self) -> Result<TreeId, SyntaxError> {
        let expected = ExpectedChild::Expression;
        let child = self.peek_first_meaningful_child();
        self.advance();
        match child {
            Some(Child::Tree(tree_id)) => Ok(*tree_id),
            Some(Child::Token(token_id)) => {
                let token = self.module.tokens.get(*token_id);
                Err(SyntaxError::UnexpectedChild {
                    expected,
                    found: FoundChild::Token(token.kind),
                    span: Some(token.span),
                })
            }
            None => Err(SyntaxError::UnexpectedChild {
                expected,
                found: FoundChild::Nothing,
                span: None,
            }),
        }
    }

    pub fn has_next(&mut self) -> bool {
        self.peek_first_meaningful_child().is_some()
    }

    /// Check whether the next meaningful child is a token of `kind`, without consuming it.
    pub fn at_token(&mut self, kind: TokenKind) -> bool {
        matches!(
            self.peek_first_meaningful_child(),
            Some(Child::Token(token_id)) if self.module.tokens.get(*token_id).kind == kind
        )
    }

    /// Skip trivia tokens and return first meaningful child without consuming it.
    fn peek_first_meaningful_child(&mut self) -> Option<&'c Child> {
        while self.in_bounds() && !self.children[self.position].is_meaningful(&self.module.tokens) {
            self.advance();
        }
        self.children.get(self.position)
    }

    fn advance(&mut self) {
        if self.in_bounds() {
            self.position += 1;
        }
    }

    fn in_bounds(&self) -> bool {
        self.position < self.children.len()
    }
}

/// Convert [TreeId] to [FoundChild], unwrapping invalid nodes.
pub fn found_child(module: &cst::Module, tree_id: TreeId) -> FoundChild {
    let tree = module.trees.get(tree_id);

    if tree.kind == TreeKind::Invalid {
        return match tree.children.first() {
            Some(Child::Token(token_id)) => {
                let token = module.tokens.get(*token_id);
                FoundChild::Token(token.kind)
            }
            _ => FoundChild::Nothing,
        };
    }

    FoundChild::Tree(tree.kind)
}

/// Unwrap the identifier text of a [TreeKind::Name] or [TreeKind::TypeName].
///
/// Panics if the tree is of another kind.
pub fn unwrap_name_tree(
    module: &cst::Module<'_>,
    name_tree: TreeId,
    errors: &mut Vec<SyntaxError>,
) -> Option<String> {
    let name_tree = module.trees.get(name_tree);
    assert!(matches!(
        name_tree.kind,
        TreeKind::Name | TreeKind::TypeName
    ));

    ChildrenCursor::new(&name_tree.children, module)
        .expect_token(TokenKind::Identifier)
        .map(|token| module.text_of(token).to_string())
        .map_err(|e| errors.push(e))
        .ok()
}

/// The span of a tree that was successfully abstracted (and is thus non-empty).
pub fn expect_span(module: &cst::Module<'_>, tree: TreeId) -> Span {
    module
        .tree_span(tree)
        .expect("successfully abstracted tree is non-empty")
}
