//! Counts and visits the nodes of an `ast::Crate`.
use rustc_ast::mut_visit::{self, MutVisitor};
use rustc_ast::visit::{self, AssocCtxt, BoundKind, Visitor};
use rustc_ast::*;
use std::collections::BTreeMap;

/// The structs of the tree that have a span of their own, apart from names and the struct inside another
/// node (`Local` in `Stmt`, `Path` around its segments).
macro_rules! nodes {
    ($each:ident) => {
        $each! {
            visit_arm(Arm) walk_arm;
            visit_attribute(Attribute) walk_attribute;
            visit_block(Block) walk_block;
            visit_expr(Expr) walk_expr;
            visit_expr_field(ExprField) walk_expr_field;
            visit_field_def(FieldDef) walk_field_def;
            visit_generic_param(GenericParam) walk_generic_param;
            visit_item(Item) walk_item;
            visit_param(Param) walk_param;
            visit_pat(Pat) walk_pat;
            visit_pat_field(PatField) walk_pat_field;
            visit_path_segment(PathSegment) walk_path_segment;
            visit_stmt(Stmt) walk_stmt;
            visit_ty(Ty) walk_ty;
            visit_use_tree(UseTree) walk_use_tree;
            visit_variant(Variant) walk_variant;
            visit_where_predicate(WherePredicate) walk_where_predicate;
        }
    };
}

/// Does as little as possible for each node.
#[derive(Default)]
pub struct Walk {
    pub nodes: u64,
}

macro_rules! walk_nodes {
    ($($visit:ident($ty:ty) $walk:ident;)*) => {
        impl<'a> Visitor<'a> for Walk {
            $(fn $visit(&mut self, node: &'a $ty) { self.nodes += 1; visit::$walk(self, node) })*
            fn visit_assoc_item(&mut self, item: &'a AssocItem, ctxt: AssocCtxt) {
                self.nodes += 1;
                visit::walk_assoc_item(self, item, ctxt)
            }
            fn visit_param_bound(&mut self, bound: &'a GenericBound, _: BoundKind) {
                self.nodes += 1;
                visit::walk_param_bound(self, bound)
            }
        }
    };
}
nodes!(walk_nodes);

/// How many nodes there are of each kind, by the lengths of their lists.
#[derive(Default)]
pub struct Count(pub BTreeMap<(&'static str, usize), u64>);

impl Count {
    fn add(&mut self, kind: &'static str, len: usize) {
        *self.0.entry((kind, len)).or_default() += 1;
    }

    fn vis(&mut self, vis: &Visibility) {
        if !matches!(vis.kind, VisibilityKind::Inherited) {
            self.add("pub", 0);
        }
    }

    fn function(&mut self, f: &Fn) {
        self.add(if f.body.is_some() { "fn" } else { "fn without body" }, f.sig.decl.inputs.len());
        if !matches!(f.sig.decl.output, FnRetTy::Default(_)) {
            self.add("fn result", 0);
        }
    }

    fn generics(&mut self, g: &Generics) {
        if !g.params.is_empty() {
            self.add("generics", g.params.len());
        }
    }
}

impl<'a> Visitor<'a> for Count {
    fn visit_expr(&mut self, e: &'a Expr) {
        use ExprKind::*;
        let (kind, len) = match &e.kind {
            Array(list) => ("expr list", list.len()),
            Call(_, args) => ("expr call", args.len()),
            MethodCall(call) => ("expr method call", call.args.len()),
            Tup(list) => ("expr tuple", list.len()),
            Binary(..) => ("expr binary", 0),
            Unary(..) => ("expr unary", 0),
            Lit(_) => ("expr literal", 0),
            Let(..) => ("expr let", 0),
            If(_, _, other) => ("expr if", other.is_some() as usize),
            While(..) => ("expr while", 0),
            ForLoop(_) => ("expr for", 0),
            Loop(..) => ("expr loop", 0),
            Match(_, arms, _) => ("expr match", arms.len()),
            Closure(c) => ("expr closure", c.fn_decl.inputs.len()),
            Block(..) => ("expr block", 0),
            Assign(..) => ("expr assign", 0),
            AssignOp(..) => ("expr assign op", 0),
            Field(_, name) => (if name.as_str().as_bytes()[0].is_ascii_digit() { "expr tuple field" } else { "expr field" }, 0),
            Index(..) => ("expr index", 0),
            Range(..) => ("expr range", 0),
            Path(_, path) if path.segments[0].ident.as_str() == "self" => ("expr self", 0),
            Path(_, path) => ("expr path", path.segments.len()),
            AddrOf(..) => ("expr ref", 0),
            Break(_, value) => ("expr break", value.is_some() as usize),
            Continue(_) => ("expr continue", 0),
            Ret(value) => ("expr return", value.is_some() as usize),
            Struct(s) => ("expr struct", s.fields.len()),
            Repeat(..) => ("expr repeat", 0),
            Paren(_) => ("expr paren", 0),
            Try(_) => ("expr try", 0),
            _ => ("expr other", 0),
        };
        self.add(kind, len);
        visit::walk_expr(self, e)
    }

    fn visit_pat(&mut self, p: &'a Pat) {
        use PatKind::*;
        let (kind, len) = match &p.kind {
            Wild => ("pat wild", 0),
            Ident(_, _, sub) => ("pat bind", sub.is_some() as usize),
            Struct(_, _, fields, _) => ("pat struct", fields.len()),
            TupleStruct(_, _, list) => ("pat tuple struct", list.len()),
            Or(list) => ("pat or", list.len()),
            Path(_, path) => ("pat path", path.segments.len()),
            Tuple(list) => ("pat tuple", list.len()),
            Expr(_) => ("pat literal", 0),
            Range(..) => ("pat range", 0),
            Slice(list) => ("pat list", list.len()),
            Rest => ("pat rest", 0),
            _ => ("pat other", 0),
        };
        self.add(kind, len);
        visit::walk_pat(self, p)
    }

    fn visit_ty(&mut self, t: &'a Ty) {
        use TyKind::*;
        let (kind, len) = match &t.kind {
            Slice(_) => ("type list", 0),
            Ref(..) => ("type ref", 0),
            FnPtr(f) => ("type fn", f.decl.inputs.len()),
            Tup(list) => ("type tuple", list.len()),
            Path(_, path) => ("type path", path.segments.len()),
            TraitObject(..) => ("type dyn", 0),
            ImplTrait(_, bounds) => ("type impl", bounds.len()),
            Paren(_) => ("type paren", 0),
            Infer => ("type infer", 0),
            ImplicitSelf => ("type of self", 0),
            _ => ("type other", 0),
        };
        self.add(kind, len);
        visit::walk_ty(self, t)
    }

    fn visit_stmt(&mut self, s: &'a Stmt) {
        let kind = match &s.kind {
            StmtKind::Let(local) => match (&local.ty, &local.kind) {
                (None, LocalKind::Init(_)) => "stmt let",
                (Some(_), LocalKind::Init(_)) => "stmt let with type",
                (_, LocalKind::InitElse(..)) => "stmt let else",
                (_, LocalKind::Decl) => "stmt let without value",
            },
            StmtKind::Item(_) => "stmt item",
            StmtKind::Expr(_) => "stmt expr",
            StmtKind::Semi(_) => "stmt semi",
            _ => "stmt other",
        };
        self.add(kind, 0);
        visit::walk_stmt(self, s)
    }

    fn visit_block(&mut self, b: &'a Block) {
        self.add("block", b.stmts.len());
        visit::walk_block(self, b)
    }

    fn visit_arm(&mut self, a: &'a Arm) {
        self.add("arm", a.guard.is_some() as usize);
        visit::walk_arm(self, a)
    }

    fn visit_expr_field(&mut self, f: &'a ExprField) {
        self.add(if f.is_shorthand { "expr field init short" } else { "expr field init" }, 0);
        visit::walk_expr_field(self, f)
    }

    fn visit_pat_field(&mut self, f: &'a PatField) {
        self.add(if f.is_shorthand { "pat field short" } else { "pat field" }, 0);
        visit::walk_pat_field(self, f)
    }

    fn visit_path_segment(&mut self, s: &'a PathSegment) {
        self.add("segment", 0);
        if let Some(args) = &s.args {
            self.add("generic args", match &**args {
                GenericArgs::AngleBracketed(a) => a.args.len(),
                _ => 0,
            });
        }
        visit::walk_path_segment(self, s)
    }

    fn visit_item(&mut self, i: &'a Item) {
        self.vis(&i.vis);
        let (kind, len) = match &i.kind {
            ItemKind::Fn(f) => {
                self.function(f);
                self.generics(&f.generics);
                ("item fn", 0)
            }
            ItemKind::Struct(_, g, data) => {
                self.generics(g);
                ("item struct", data.fields().len())
            }
            ItemKind::Enum(_, g, e) => {
                self.generics(g);
                ("item enum", e.variants.len())
            }
            ItemKind::Trait(t) => {
                self.generics(&t.generics);
                ("item trait", t.items.len())
            }
            ItemKind::Impl(i) => {
                self.generics(&i.generics);
                (if i.of_trait.is_some() { "item impl trait" } else { "item impl" }, i.items.len())
            }
            ItemKind::Const(_) => ("item const", 0),
            ItemKind::Use(_) => ("item use", 0),
            _ => ("item other", 0),
        };
        self.add(kind, len);
        if !i.attrs.is_empty() {
            self.add("attributes", i.attrs.len());
        }
        visit::walk_item(self, i)
    }

    fn visit_assoc_item(&mut self, i: &'a AssocItem, ctxt: AssocCtxt) {
        self.vis(&i.vis);
        match &i.kind {
            AssocItemKind::Fn(f) => {
                self.function(f);
                self.generics(&f.generics);
            }
            _ => self.add("item type", 0),
        }
        if !i.attrs.is_empty() {
            self.add("attributes", i.attrs.len());
        }
        visit::walk_assoc_item(self, i, ctxt)
    }

    fn visit_field_def(&mut self, f: &'a FieldDef) {
        self.vis(&f.vis);
        self.add(if f.ident.is_some() { "field" } else { "field without name" }, 0);
        if !f.attrs.is_empty() {
            self.add("attributes", f.attrs.len());
        }
        visit::walk_field_def(self, f)
    }

    fn visit_variant(&mut self, v: &'a Variant) {
        self.add("variant", v.data.fields().len());
        visit::walk_variant(self, v)
    }

    fn visit_param(&mut self, p: &'a Param) {
        self.add("param", 0);
        visit::walk_param(self, p)
    }

    fn visit_param_bound(&mut self, b: &'a GenericBound, _: BoundKind) {
        self.add("bound", 0);
        visit::walk_param_bound(self, b)
    }

    fn visit_use_tree(&mut self, u: &'a UseTree) {
        self.add("use tree", if let UseTreeKind::Nested { items, .. } = &u.kind { items.len() } else { 0 });
        visit::walk_use_tree(self, u)
    }
}

/// Drops the tokens that a `#[derive]` keeps in the tree. Through them, it owns those of the whole file.
pub struct DropTokens;

impl MutVisitor for DropTokens {
    fn visit_item(&mut self, i: &mut Item) {
        i.tokens = None;
        mut_visit::walk_item(self, i)
    }

    fn visit_assoc_item(&mut self, i: &mut AssocItem, ctxt: AssocCtxt) {
        i.tokens = None;
        mut_visit::walk_assoc_item(self, i, ctxt)
    }

    fn visit_expr(&mut self, e: &mut Expr) {
        e.tokens = None;
        mut_visit::walk_expr(self, e)
    }

    fn visit_local(&mut self, l: &mut Local) {
        l.tokens = None;
        mut_visit::walk_local(self, l)
    }

    fn visit_attribute(&mut self, a: &mut Attribute) {
        if let AttrKind::Normal(normal) = &mut a.kind {
            normal.tokens = None;
        }
    }
}
