use crate::syntax::cst::{Child, Module, Tree, TreeArena, TreeId, TreeKind};
use crate::syntax::parsing::event::ParsingEvent;
use crate::syntax::token::{TokenArena, TokenId};
use crate::util::arena::ArenaId;

pub fn build_cst<'src>(
    source: &'src str,
    tokens: TokenArena,
    events: &[ParsingEvent],
) -> Module<'src> {
    let mut builder = CstBuilder::new(tokens);
    for event in events {
        match event {
            ParsingEvent::Open { kind } => builder.open(*kind),
            ParsingEvent::Close => builder.close(),
            ParsingEvent::Advance => builder.advance(),
        }
    }
    builder.finish(source)
}

struct CstBuilder {
    tokens: TokenArena,
    next_token: usize,

    trees: TreeArena,
    root: Option<TreeId>,

    children: Vec<Child>,
    open: Vec<OpenTree>,
}

struct OpenTree {
    kind: TreeKind,
    first_child: usize,
}

impl CstBuilder {
    pub fn new(tokens: TokenArena) -> Self {
        Self {
            tokens,
            next_token: 0,
            trees: TreeArena::new(),
            root: None,
            children: Vec::new(),
            open: Vec::new(),
        }
    }

    pub fn open(&mut self, kind: TreeKind) {
        assert!(self.root.is_none());

        if !self.open.is_empty() {
            self.eat_trivia();
        }

        self.open.push(OpenTree {
            kind,
            first_child: self.children.len(),
        });
    }

    pub fn advance(&mut self) {
        assert!(!self.open.is_empty());
        self.eat_trivia();
        assert!(self.next_token < self.tokens.len());
        self.push_token();
    }

    pub fn close(&mut self) {
        let OpenTree { kind, first_child } =
            self.open.pop().expect("Close must have a matching Open");

        let is_root = self.open.is_empty();
        if is_root {
            // the root takes trailing trivia
            self.eat_trivia();
        }

        let children = self.children.split_off(first_child);
        let id = self.trees.insert(Tree { kind, children });

        if is_root {
            self.root = Some(id);
        } else {
            self.children.push(Child::Tree(id))
        }
    }

    pub fn finish<'src>(self, source: &'src str) -> Module<'src> {
        let Self {
            tokens,
            next_token,
            trees,
            root,
            children: _,
            open,
        } = self;

        assert!(open.is_empty());
        assert_eq!(next_token, tokens.len());

        Module {
            source,
            tokens,
            trees,
            root: root.expect("must produce a root tree"),
        }
    }

    fn eat_trivia(&mut self) {
        while let Some(token) = self.tokens.inner().get(self.next_token)
            && token.kind.is_trivia()
        {
            self.push_token();
        }
    }

    fn push_token(&mut self) {
        let id = TokenId::from_index(self.next_token);
        self.children.push(Child::Token(id));
        self.next_token += 1;
    }
}
