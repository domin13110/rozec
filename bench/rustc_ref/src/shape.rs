//! Writes a tree of rustc as text, to compare with what rozec makes of the same source.
use rustc_ast::*;
use rustc_parse::lexer::StripTokens;
use rustc_session::parse::ParseSess;
use rustc_span::{FileName, Ident, edition::Edition, kw};

/// Writes what is in the tree, with the same brackets as `parser/shape_tests.blood`.
struct Shape<'a> {
    out: String,
    sess: &'a ParseSess,
    /// There is something that Rozette's tree can't hold.
    is_foreign: bool,
}

macro_rules! p { ($d:expr, $($t:tt)*) => { { use std::fmt::Write; write!($d.out, $($t)*).unwrap() } } }
impl<'a> Shape<'a> {
    fn list<T>(&mut self, xs: impl IntoIterator<Item = T>, sep: &str, mut f: impl FnMut(&mut Self, T)) {
        let mut first = true;
        for x in xs {
            if !first {
                self.out.push_str(sep)
            }
            first = false;
            f(self, x)
        }
    }
    fn id(&mut self, i: Ident) {
        let s = i.to_string();
        self.out.push_str(s.strip_prefix("r#").unwrap_or(&s));
    }
    fn snip(&mut self, sp: rustc_span::Span) {
        let s = self.sess.source_map().span_to_snippet(sp).unwrap();
        self.out.push_str(&s)
    }
    fn vis(&mut self, v: &Visibility) {
        match &v.kind {
            VisibilityKind::Public => p!(self, "pub "),
            VisibilityKind::Inherited => {}
            VisibilityKind::Restricted { path, .. } => {
                p!(self, "pub(");
                self.path(&None, path, true);
                p!(self, ") ")
            }
        }
    }
    fn stmts(&mut self, ss: &[Stmt]) {
        self.list(ss, " ", |d, s| d.stmt(s))
    }
    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Let(l) => {
                p!(self, "let ");
                self.pat(&l.pat);
                if let Some(t) = &l.ty {
                    p!(self, ": ");
                    self.ty(t)
                }
                match &l.kind {
                    LocalKind::Decl => {}
                    LocalKind::Init(e) => {
                        p!(self, " = ");
                        self.expr(e)
                    }
                    LocalKind::InitElse(e, b) => {
                        p!(self, " = ");
                        self.expr(e);
                        p!(self, " else ");
                        self.block(b)
                    }
                }
                p!(self, ";")
            }
            StmtKind::Item(i) => self.item(i),
            StmtKind::Expr(e) => self.expr(e),
            StmtKind::Semi(e) => {
                self.expr(e);
                p!(self, ";")
            }
            StmtKind::Empty => p!(self, ";"),
            StmtKind::MacCall(_) => self.is_foreign = true,
        }
    }
    fn block(&mut self, b: &Block) {
        if b.rules != BlockCheckMode::Default {
            self.is_foreign = true
        }
        p!(self, "{{");
        self.stmts(&b.stmts);
        p!(self, "}}")
    }
    fn exprs(&mut self, es: &[Box<Expr>]) {
        self.list(es, ", ", |d, e| d.expr(e))
    }
    fn lab(&mut self, l: &Option<Label>) {
        if let Some(l) = l {
            self.id(l.ident);
            p!(self, ": ")
        }
    }
    fn expr(&mut self, e: &Expr) {
        use ExprKind::*;
        if !e.attrs.is_empty() {
            self.is_foreign = true
        }
        match &e.kind {
            Array(v) => {
                p!(self, "[");
                self.exprs(v);
                p!(self, "]")
            }
            Call(f, a) => {
                self.expr(f);
                p!(self, "(");
                self.exprs(a);
                p!(self, ")")
            }
            MethodCall(m) => {
                self.expr(&m.receiver);
                p!(self, ".");
                self.id(m.seg.ident);
                if let Some(a) = &m.seg.args {
                    if !empty(a) {
                        p!(self, "::");
                        self.gargs(a)
                    }
                }
                p!(self, "(");
                self.exprs(&m.args);
                p!(self, ")")
            }
            Tup(v) => {
                p!(self, "(");
                self.exprs(v);
                p!(self, "{}", if v.len() == 1 { ",)" } else { ")" })
            }
            Binary(op, a, b) => {
                p!(self, "(");
                self.expr(a);
                p!(self, " {} ", op.node.as_str());
                self.expr(b);
                p!(self, ")")
            }
            Unary(op, a) => {
                p!(self, "({}", op.as_str());
                self.expr(a);
                p!(self, ")")
            }
            Lit(_) => self.snip(e.span),
            Let(pt, v, ..) => {
                p!(self, "(let ");
                self.pat(pt);
                p!(self, " = ");
                self.expr(v);
                p!(self, ")")
            }
            If(c, t, o) => {
                p!(self, "if ");
                self.expr(c);
                p!(self, " ");
                self.block(t);
                if let Some(o) = o {
                    p!(self, " else ");
                    self.expr(o)
                }
            }
            While(c, b, l) => {
                self.lab(l);
                p!(self, "while ");
                self.expr(c);
                p!(self, " ");
                self.block(b)
            }
            ForLoop(f) => {
                self.lab(&f.label);
                p!(self, "for ");
                self.pat(&f.pat);
                p!(self, " in ");
                self.expr(&f.iter);
                p!(self, " ");
                self.block(&f.body)
            }
            Loop(b, l, _) => {
                self.lab(l);
                p!(self, "loop ");
                self.block(b)
            }
            Match(v, arms, _) => {
                p!(self, "match ");
                self.expr(v);
                p!(self, " {{");
                self.list(arms, ", ", |d, a| {
                    if !a.attrs.is_empty() {
                        d.is_foreign = true
                    }
                    d.pat(&a.pat);
                    if let Some(g) = &a.guard {
                        p!(d, " if ");
                        d.expr(&g.cond)
                    }
                    p!(d, " => ");
                    match &a.body {
                        Some(b) => d.expr(b),
                        None => d.is_foreign = true,
                    }
                });
                p!(self, "}}")
            }
            Closure(c) => {
                p!(self, "{}", if matches!(c.capture_clause, CaptureBy::Value { .. }) { "(move |" } else { "(|" });
                if c.coroutine_marker.is_some() || !matches!(c.constness, Const::No) {
                    self.is_foreign = true
                }
                self.list(&c.fn_decl.inputs, ", ", |d, x| {
                    d.pat(&x.pat);
                    if !matches!(x.ty.kind, TyKind::Infer) || x.ty.span != x.pat.span {
                        p!(d, ": ");
                        d.ty(&x.ty)
                    }
                });
                p!(self, "| ");
                if let FnRetTy::Ty(t) = &c.fn_decl.output {
                    p!(self, "-> ");
                    self.ty(t);
                    p!(self, " ")
                }
                self.expr(&c.body);
                p!(self, ")")
            }
            Block(b, l) => {
                self.lab(l);
                self.block(b)
            }
            Assign(a, b, _) => {
                p!(self, "(");
                self.expr(a);
                p!(self, " = ");
                self.expr(b);
                p!(self, ")")
            }
            AssignOp(op, a, b) => {
                p!(self, "(");
                self.expr(a);
                p!(self, " {} ", op.node.as_str());
                self.expr(b);
                p!(self, ")")
            }
            Field(a, n) => {
                self.expr(a);
                p!(self, ".");
                self.id(*n)
            }
            Index(a, b, _) => {
                self.expr(a);
                p!(self, "[");
                self.expr(b);
                p!(self, "]")
            }
            Range(a, b, l) => {
                p!(self, "(");
                if let Some(a) = a {
                    self.expr(a)
                }
                p!(self, "{}", if matches!(l, RangeLimits::Closed) { "..=" } else { ".." });
                if let Some(b) = b {
                    self.expr(b)
                }
                p!(self, ")")
            }
            Underscore => p!(self, "_"),
            Path(q, pt) => self.path(q, pt, true),
            AddrOf(BorrowKind::Ref, m, a) => {
                p!(self, "{}", if m.is_mut() { "(&mut " } else { "(&" });
                self.expr(a);
                p!(self, ")")
            }
            Break(l, v) => {
                p!(self, "(break");
                if let Some(l) = l {
                    p!(self, " ");
                    self.id(l.ident)
                }
                if let Some(v) = v {
                    p!(self, " ");
                    self.expr(v)
                }
                p!(self, ")")
            }
            Continue(l) => {
                p!(self, "(continue");
                if let Some(l) = l {
                    p!(self, " ");
                    self.id(l.ident)
                }
                p!(self, ")")
            }
            Ret(v) => {
                p!(self, "(return");
                if let Some(v) = v {
                    p!(self, " ");
                    self.expr(v)
                }
                p!(self, ")")
            }
            Struct(s) => {
                self.path(&s.qself, &s.path, true);
                p!(self, " {{");
                self.list(&s.fields, ", ", |d, f| {
                    d.id(f.ident);
                    if !f.is_shorthand {
                        p!(d, ": ");
                        d.expr(&f.expr)
                    }
                });
                let c = if s.fields.is_empty() { "" } else { ", " };
                match &s.rest {
                    StructRest::Base(b) => {
                        p!(self, "{c}..");
                        self.expr(b)
                    }
                    StructRest::Rest(_) => p!(self, "{c}.."),
                    _ => {}
                }
                p!(self, "}}")
            }
            Repeat(a, n) => {
                p!(self, "[");
                self.expr(a);
                p!(self, "; ");
                self.expr(&n.value);
                p!(self, "]")
            }
            Paren(a) => {
                p!(self, "(");
                self.expr(a);
                p!(self, ")")
            }
            Try(a) => {
                self.expr(a);
                p!(self, "?")
            }
            _ => self.is_foreign = true,
        }
    }
    fn path(&mut self, q: &Option<Box<QSelf>>, pt: &Path, val: bool) {
        let n = q.as_ref().map_or(0, |q| q.position);
        if let Some(q) = q {
            p!(self, "<");
            self.ty(&q.ty);
            if n > 0 {
                p!(self, " as ");
                self.segs(&pt.segments[..n], false)
            }
            p!(self, ">::");
        }
        self.segs(&pt.segments[n..], val)
    }
    fn segs(&mut self, s: &[PathSegment], val: bool) {
        if s[0].ident.name == kw::PathRoot {
            self.is_foreign = true
        }
        self.list(s, "::", |d, s| {
            d.id(s.ident);
            if let Some(a) = &s.args {
                if val {
                    p!(d, "::")
                }
                d.gargs(a)
            }
        })
    }
    fn gargs(&mut self, a: &GenericArgs) {
        match a {
            GenericArgs::AngleBracketed(a) => {
                p!(self, "<");
                self.list(&a.args, ", ", |d, a| match a {
                    AngleBracketedArg::Arg(GenericArg::Type(t)) => d.ty(t),
                    AngleBracketedArg::Arg(_) => d.is_foreign = true,
                    AngleBracketedArg::Constraint(c) => {
                        d.id(c.ident);
                        if let Some(a) = &c.gen_args {
                            d.gargs(a)
                        }
                        match &c.kind {
                            AssocItemConstraintKind::Equality { term: Term::Ty(t) } => {
                                p!(d, " = ");
                                d.ty(t)
                            }
                            AssocItemConstraintKind::Bound { bounds } => {
                                p!(d, ": ");
                                d.bounds(bounds)
                            }
                            _ => d.is_foreign = true,
                        }
                    }
                });
                p!(self, ">")
            }
            _ => self.is_foreign = true,
        }
    }
    fn bounds(&mut self, b: &[GenericBound]) {
        self.list(b, " + ", |d, b| match b {
            GenericBound::Trait(t) => {
                if !t.bound_generic_params.is_empty() || t.modifiers != TraitBoundModifiers::NONE {
                    d.is_foreign = true
                }
                d.path(&None, &t.trait_ref.path, false)
            }
            _ => d.is_foreign = true,
        })
    }
    fn ty(&mut self, t: &Ty) {
        use TyKind::*;
        match &t.kind {
            Slice(t) => {
                p!(self, "[");
                self.ty(t);
                p!(self, "]")
            }
            Ref(None, t) => {
                p!(self, "{}", if t.mutbl.is_mut() { "&mut " } else { "&" });
                self.ty(&t.ty)
            }
            FnPtr(f) => {
                if !f.generic_params.is_empty() || !matches!(f.safety, Safety::Default) || !matches!(f.ext, Extern::None) {
                    self.is_foreign = true
                }
                p!(self, "fn(");
                self.list(&f.decl.inputs, ", ", |d, x| {
                    match &x.pat.kind {
                        PatKind::Missing => {}
                        PatKind::Ident(_, i, _) => {
                            d.id(*i);
                            p!(d, ": ")
                        }
                        PatKind::Wild => p!(d, "_: "),
                        _ => d.is_foreign = true,
                    }
                    d.ty(&x.ty)
                });
                p!(self, ")");
                if let FnRetTy::Ty(t) = &f.decl.output {
                    p!(self, " -> ");
                    self.ty(t)
                }
            }
            Never => p!(self, "!"),
            Tup(v) => {
                p!(self, "(");
                self.list(v, ", ", |d, t| d.ty(t));
                p!(self, "{}", if v.len() == 1 { ",)" } else { ")" })
            }
            Path(q, pt) => self.path(q, pt, false),
            TraitObject(b, TraitObjectSyntax::Dyn) => {
                if b.len() != 1 {
                    self.is_foreign = true
                }
                p!(self, "dyn ");
                self.bounds(b)
            }
            ImplTrait(_, b) => {
                p!(self, "impl ");
                self.bounds(b)
            }
            Paren(t) => {
                p!(self, "(");
                self.ty(t);
                p!(self, ")")
            }
            Infer => p!(self, "_"),
            _ => self.is_foreign = true,
        }
    }
    fn pats(&mut self, v: &[Pat], s: &str) {
        self.list(v, s, |d, x| d.pat(x))
    }
    fn pat(&mut self, x: &Pat) {
        use PatKind::*;
        match &x.kind {
            Wild => p!(self, "_"),
            Rest => p!(self, ".."),
            Ident(BindingMode(ByRef::No, m), i, s) => {
                if m.is_mut() {
                    p!(self, "mut ")
                }
                self.id(*i);
                if let Some(s) = s {
                    p!(self, " @ ");
                    self.pat(s)
                }
            }
            Struct(q, pt, f, r) => {
                self.path(q, pt, true);
                p!(self, " {{");
                self.list(f, ", ", |d, f| {
                    if !f.attrs.is_empty() {
                        d.is_foreign = true
                    }
                    if !f.is_shorthand {
                        d.id(f.ident);
                        p!(d, ": ")
                    }
                    d.pat(&f.pat)
                });
                if let PatFieldsRest::Rest(_) = r {
                    p!(self, "{}", if f.is_empty() { ".." } else { ", .." })
                }
                p!(self, "}}")
            }
            TupleStruct(q, pt, v) => {
                self.path(q, pt, true);
                p!(self, "(");
                self.pats(v, ", ");
                p!(self, ")")
            }
            Or(v) if v.len() == 1 => self.pat(&v[0]),
            Or(v) => {
                p!(self, "(");
                self.pats(v, " | ");
                p!(self, ")")
            }
            Path(q, pt) => self.path(q, pt, true),
            Tuple(v) => {
                p!(self, "(");
                self.pats(v, ", ");
                p!(self, "{}", if v.len() == 1 { ",)" } else { ")" })
            }
            Slice(v) => {
                p!(self, "[");
                self.pats(v, ", ");
                p!(self, "]")
            }
            Expr(e) => self.expr(e),
            Range(a, b, r) => {
                p!(self, "(");
                if let Some(a) = a {
                    self.expr(a)
                }
                p!(self, "{}", if matches!(r.node, RangeEnd::Excluded) { ".." } else { "..=" });
                if let Some(b) = b {
                    self.expr(b)
                }
                p!(self, ")")
            }
            Paren(a) => {
                p!(self, "(");
                self.pat(a);
                p!(self, ")")
            }
            _ => self.is_foreign = true,
        }
    }
    fn attrs(&mut self, a: &[Attribute]) {
        let mut doc = false;
        for a in a {
            if a.is_doc_comment() {
                if !doc {
                    p!(self, "/// ")
                }
                doc = true
            } else {
                doc = false;
                p!(self, "#[");
                match a.meta() {
                    Some(m) => self.meta(&m),
                    None => self.is_foreign = true,
                }
                p!(self, "] ")
            }
        }
    }
    fn meta(&mut self, m: &MetaItem) {
        self.path(&None, &m.path, true);
        match &m.kind {
            MetaItemKind::Word => {}
            MetaItemKind::List(v) => {
                p!(self, "(");
                self.list(v, ", ", |d, i| match i.meta_item() {
                    Some(m) => d.meta(m),
                    None => d.is_foreign = true,
                });
                p!(self, ")")
            }
            MetaItemKind::NameValue(l) => {
                p!(self, " = ");
                self.snip(l.span)
            }
        }
    }
    fn generics(&mut self, g: &Generics) {
        if g.params.is_empty() {
            return;
        }
        p!(self, "<");
        self.list(&g.params, ", ", |d, x| {
            d.id(x.ident);
            if !x.bounds.is_empty() {
                p!(d, ": ");
                d.bounds(&x.bounds)
            }
            match &x.kind {
                GenericParamKind::Type { default } => {
                    if let Some(t) = default {
                        p!(d, " = ");
                        d.ty(t)
                    }
                }
                _ => d.is_foreign = true,
            }
        });
        p!(self, ">")
    }
    fn wher(&mut self, w: &WhereClause) {
        let mut first = true;
        for x in &w.predicates {
            p!(self, "{}", if first { " where " } else { ", " });
            first = false;
            match &x.kind {
                WherePredicateKind::BoundPredicate(b) => {
                    if !b.bound_generic_params.is_empty() {
                        self.is_foreign = true
                    }
                    self.ty(&b.bounded_ty);
                    p!(self, ": ");
                    self.bounds(&b.bounds)
                }
                _ => self.is_foreign = true,
            }
        }
    }
    fn func(&mut self, f: &Fn) {
        let h = &f.sig.header;
        if h.coroutine_marker.is_some() || !matches!(h.safety, Safety::Default) || !matches!(h.ext, Extern::None) || !matches!(h.constness, Const::No) {
            self.is_foreign = true
        }
        p!(self, "fn ");
        self.id(f.ident);
        self.generics(&f.generics);
        p!(self, "(");
        self.list(&f.sig.decl.inputs, ", ", |d, x| {
            if !x.attrs.is_empty() {
                d.is_foreign = true
            }
            if let Some(s) = x.to_self() {
                match &s.node {
                    SelfKind::Value(m) => p!(d, "{}self", if m.is_mut() { "mut " } else { "" }),
                    SelfKind::Region(None, m) => p!(d, "&{}self", if m.is_mut() { "mut " } else { "" }),
                    _ => d.is_foreign = true,
                }
                return;
            }
            d.pat(&x.pat);
            p!(d, ": ");
            d.ty(&x.ty)
        });
        p!(self, ")");
        if let FnRetTy::Ty(t) = &f.sig.decl.output {
            p!(self, " -> ");
            self.ty(t)
        }
        self.wher(&f.generics.where_clause);
        match &f.body {
            Some(b) => {
                p!(self, " ");
                self.block(b)
            }
            None => p!(self, ";"),
        }
    }
    fn fields(&mut self, v: &VariantData) {
        let (o, f, c) = match v {
            VariantData::Unit(_) => return,
            VariantData::Tuple(f, _) => ("(", f, ")"),
            VariantData::Struct { fields, .. } => (" {", fields, "}"),
        };
        self.out.push_str(o);
        self.list(f, ", ", |d, f| {
            d.attrs(&f.attrs);
            d.vis(&f.vis);
            if let Some(i) = f.ident {
                d.id(i);
                p!(d, ": ")
            }
            d.ty(&f.ty)
        });
        self.out.push_str(c)
    }
    fn alias(&mut self, t: &TyAlias) {
        p!(self, "type ");
        self.id(t.ident);
        self.generics(&t.generics);
        if !t.bounds.is_empty() {
            p!(self, ": ");
            self.bounds(&t.bounds)
        }
        if let Some(t) = &t.ty {
            p!(self, " = ");
            self.ty(t)
        }
        if !t.generics.where_clause.predicates.is_empty() {
            self.is_foreign = true
        }
        self.wher(&t.after_where_clause);
        p!(self, ";")
    }
    fn konst(&mut self, c: &ConstItem) {
        p!(self, "const ");
        self.id(c.ident);
        if !matches!(c.ty.kind, TyKind::Infer) {
            p!(self, ": ");
            self.ty(&c.ty)
        }
        if let Some(e) = &c.body {
            p!(self, " = ");
            self.expr(e)
        }
        p!(self, ";")
    }
    fn assoc(&mut self, v: &[Box<AssocItem>]) {
        p!(self, " {{");
        self.list(v, " ", |d, i| {
            d.attrs(&i.attrs);
            d.vis(&i.vis);
            match &i.kind {
                AssocItemKind::Fn(f) => d.func(f),
                AssocItemKind::Type(t) => d.alias(t),
                AssocItemKind::Const(c) => d.konst(c),
                _ => d.is_foreign = true,
            }
        });
        p!(self, "}}")
    }
    fn item(&mut self, i: &Item) {
        self.attrs(&i.attrs);
        self.vis(&i.vis);
        use ItemKind::*;
        match &i.kind {
            Fn(f) => self.func(f),
            Use(t) => {
                p!(self, "use ");
                self.use_(t);
                p!(self, ";")
            }
            Const(c) => self.konst(c),
            TyAlias(t) => self.alias(t),
            Struct(n, g, v) => {
                p!(self, "struct ");
                self.id(*n);
                self.generics(g);
                if let VariantData::Tuple(..) = v {
                    self.fields(v);
                    self.wher(&g.where_clause)
                } else {
                    self.wher(&g.where_clause);
                    self.fields(v)
                }
                if !matches!(v, VariantData::Struct { .. }) {
                    p!(self, ";")
                }
            }
            Enum(n, g, e) => {
                p!(self, "enum ");
                self.id(*n);
                self.generics(g);
                self.wher(&g.where_clause);
                p!(self, " {{");
                self.list(&e.variants, ", ", |d, v| {
                    d.attrs(&v.attrs);
                    d.id(v.ident);
                    d.fields(&v.data);
                    if v.disr_expr.is_some() {
                        d.is_foreign = true
                    }
                });
                p!(self, "}}")
            }
            Trait(t) => {
                p!(self, "trait ");
                self.id(t.ident);
                self.generics(&t.generics);
                if !t.bounds.is_empty() {
                    p!(self, ": ");
                    self.bounds(&t.bounds)
                }
                self.wher(&t.generics.where_clause);
                self.assoc(&t.items)
            }
            Impl(t) => {
                p!(self, "impl");
                self.generics(&t.generics);
                p!(self, " ");
                if let Some(h) = &t.of_trait {
                    self.path(&None, &h.trait_ref.path, false);
                    p!(self, " for ")
                }
                self.ty(&t.self_ty);
                self.wher(&t.generics.where_clause);
                self.assoc(&t.items)
            }
            _ => self.is_foreign = true,
        }
    }
    fn use_(&mut self, t: &UseTree) {
        let none = t.prefix.segments.is_empty();
        match &t.kind {
            UseTreeKind::Simple(r) => {
                self.path(&None, &t.prefix, true);
                if let Some(r) = r {
                    p!(self, " as ");
                    self.id(*r)
                }
            }
            UseTreeKind::Glob(_) => {
                if !none {
                    self.path(&None, &t.prefix, true);
                    p!(self, "::")
                }
                p!(self, "*")
            }
            UseTreeKind::Nested { items, .. } => {
                if !none {
                    self.path(&None, &t.prefix, true);
                    p!(self, "::")
                }
                p!(self, "{{");
                self.list(items, ", ", |d, t| d.use_(&t.inner));
                p!(self, "}}")
            }
        }
    }
}
fn empty(a: &GenericArgs) -> bool {
    matches!(a, GenericArgs::AngleBracketed(a) if a.args.is_empty())
}

/// What rustc makes of a source: its shape, or nothing if it is an error. Gives `None` if Rozette can't have it.
fn shape(src: &str) -> Option<String> {
    let sess = ParseSess::new();
    let parsed = rustc_parse::new_parser_from_source_str(&sess, FileName::anon_source_code(src), src.to_string(), StripTokens::Nothing);
    let krate = match parsed {
        Ok(mut p) => p.parse_crate_mod().map_err(|e| e.cancel()).ok(),
        Err(errors) => {
            errors.into_iter().for_each(|e| {
                e.cancel();
            });
            None
        }
    };
    let Some(krate) = krate.filter(|_| sess.dcx().has_errors().is_none()) else { return Some(String::new()) };
    let mut s = Shape { out: String::new(), sess: &sess, is_foreign: false };
    s.list(&krate.items, " ", |s, i| s.item(i));
    (!s.is_foreign).then_some(s.out)
}

/// For a file with a source on each line, in which `\n` stands for a new line: writes below each of them, after a space,
/// what rustc makes of it. Nothing there is an error. What was there before goes, and so do sources that Rozette can't have.
pub fn rewrite(path: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    let mut out = String::new();
    for line in text.lines().filter(|l| !l.starts_with(' ')) {
        let src = line.replace("\\n", "\n");
        let found = rustc_span::create_session_globals_then(Edition::Edition2024, &[], None, || {
            // rustc panics in some of its error messages.
            std::panic::catch_unwind(|| shape(&src)).unwrap_or(Some(String::new()))
        });
        if let Some(shape) = found {
            out.push_str(&format!("{line}\n {shape}\n"))
        }
    }
    std::fs::write(path, out).unwrap();
}
