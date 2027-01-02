//! Real code that both languages can parse: rustc's own source, changed token by token to what Rozette has too.
//! What still has something that only Rust has is left out, item by item.
use rustc_ast::visit::{self, AssocCtxt, BoundKind, FnKind, Visitor};
use rustc_ast::*;
use rustc_lexer::{DocStyle, LiteralKind, TokenKind as T};
use rustc_parse::lexer::StripTokens;
use rustc_session::parse::ParseSess;
use rustc_span::{FileName, Span, edition::Edition};
use std::path::Path;

fn is_number(s: &str) -> bool {
    matches!(s, "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8" | "u16" | "u32" | "u64" | "u128" | "usize" | "f16" | "f32" | "f64" | "f128")
}

/// Replaces names of types, literals, macros, casts and references to text, and drops lifetimes and attributes.
fn convert(src: &str) -> String {
    let (mut tokens, mut at) = (Vec::new(), 0);
    for t in rustc_lexer::tokenize(src, rustc_lexer::FrontmatterAllowed::No) {
        tokens.push((t.kind, &src[at..at + t.len as usize]));
        at += t.len as usize;
    }
    let text = |i: usize| tokens.get(i).map_or("", |t| t.1);
    let is_gap = |k: &T| matches!(k, T::Whitespace | T::LineComment { .. } | T::BlockComment { .. });
    let next = |i: usize| (i + 1..tokens.len()).find(|j| !is_gap(&tokens[*j].0)).unwrap_or(tokens.len());
    let mut out = String::new();
    let (mut i, mut after_dot) = (0, false);
    while i < tokens.len() {
        let (kind, s) = (&tokens[i].0, tokens[i].1);
        let n = next(i);
        let mut go_to = i + 1;
        match kind {
            T::LineComment { doc_style: Some(DocStyle::Inner) } | T::BlockComment { doc_style: Some(_), .. } => {}
            T::Pound if text(n) == "[" || (text(n) == "!" && text(next(n)) == "[") => {
                let mut depth = 0;
                go_to = n;
                while go_to < tokens.len() {
                    depth += match text(go_to) { "[" => 1, "]" => -1, _ => 0 };
                    go_to += 1;
                    if depth == 0 && text(go_to - 1) == "]" {
                        break;
                    }
                }
            }
            T::Lifetime { .. } => {
                let before = out.trim_end();
                let is_label = (text(n) == ":" && matches!(text(next(n)), "loop" | "while" | "for" | "{")) || before.ends_with("break") || before.ends_with("continue");
                if is_label {
                    out.push_str(s)
                } else if matches!(text(n), "," | "+") {
                    go_to = n + 1
                }
            }
            T::Literal { kind: LiteralKind::Str { .. }, .. } => out.push_str(s),
            T::Literal { kind: LiteralKind::Int { .. } | LiteralKind::Float { .. }, suffix_start } => {
                let number = &s[..*suffix_start as usize];
                // Indexes start at 1.
                let is_index = after_dot || (out.ends_with('[') && text(n) == "]");
                out.push_str(if number == "0" && is_index { "1" } else if after_dot { "1.1" } else { number })
            }
            T::Literal { kind: LiteralKind::Byte { .. }, .. } => out.push('7'),
            T::Literal { .. } => out.push_str("\"c\""),
            T::Ident => match s {
                "as" if is_number(text(n)) => {
                    out.truncate(out.trim_end().len());
                    out.push_str(&format!(".as_{}()", text(n)));
                    go_to = n + 1
                }
                "String" | "char" => out.push_str("str"),
                "Vec" => out.push_str("List"),
                "Box" | "Rc" | "Arc" | "RefCell" | "Mutex" => out.push_str("Shared"),
                _ if is_number(s) => out.push_str("number"),
                "unsafe" if text(n) == "{" => {}
                "const" if text(n) == "fn" => {}
                "ref" => {}
                _ => {
                    out.push_str(s);
                    if text(i + 1) == "!" && matches!(text(i + 2), "(" | "[") && s != "macro_rules" {
                        go_to = i + 2
                    }
                }
            },
            T::And => {
                let mut to = n;
                if matches!(tokens.get(to), Some((T::Lifetime { .. }, _))) {
                    to = next(to)
                }
                let is_mut = text(to) == "mut";
                if is_mut {
                    to = next(to)
                }
                if matches!(text(to), "str" | "bool" | "Option" | "String" | "char") || is_number(text(to)) {
                    go_to = if is_mut { to } else { i + 1 }
                } else {
                    out.push_str(s)
                }
            }
            _ => out.push_str(s),
        }
        if !is_gap(kind) {
            after_dot = *kind == T::Dot
        }
        i = go_to;
    }
    out
}

/// Finds what Rozette doesn't have.
#[derive(Default)]
struct Foreign(bool);

impl Foreign {
    fn wrong(&mut self, is_wrong: bool) {
        self.0 |= is_wrong
    }

    fn function(&mut self, f: &Fn) {
        let h = &f.sig.header;
        let is_plain = h.coroutine_marker.is_none() && matches!(h.safety, Safety::Default) && matches!(h.ext, Extern::None) && matches!(h.constness, Const::No);
        self.wrong(!is_plain || !matches!(f.defaultness, Defaultness::Implicit));
        for p in &f.sig.decl.inputs {
            self.wrong(p.to_self().is_some_and(|s| matches!(s.node, SelfKind::Explicit(..))))
        }
    }
}

impl<'a> Visitor<'a> for Foreign {
    fn visit_expr(&mut self, e: &'a Expr) {
        use ExprKind::*;
        self.wrong(!e.attrs.is_empty());
        self.wrong(match &e.kind {
            Struct(s) => s.qself.is_some() || matches!(s.rest, StructRest::Rest(_)) || s.fields.iter().any(|f| f.ident.as_str().as_bytes()[0].is_ascii_digit()),
            Closure(c) => c.coroutine_marker.is_some() || !matches!(c.constness, Const::No),
            Array(_) | Call(..) | MethodCall(_) | Tup(_) | Binary(..) | Unary(..) | Lit(_) | Let(..) | If(..) | While(..) | ForLoop(_) | Loop(..) | Match(..) | Block(..) | Assign(..)
            | AssignOp(..) | Field(..) | Index(..) | Range(..) | Path(..) | AddrOf(BorrowKind::Ref, ..) | Break(..) | Continue(_) | Ret(_) | Repeat(..) | Paren(_) | Try(_) => false,
            _ => true,
        });
        visit::walk_expr(self, e)
    }

    fn visit_pat(&mut self, p: &'a Pat) {
        use PatKind::*;
        self.wrong(match &p.kind {
            Ident(BindingMode(by_ref, _), ..) => *by_ref != ByRef::No,
            Struct(q, _, fields, _) => q.is_some() || fields.iter().any(|f| !f.attrs.is_empty() || f.ident.as_str().as_bytes()[0].is_ascii_digit()),
            TupleStruct(q, ..) => q.is_some(),
            Wild | Rest | Or(_) | Path(..) | Tuple(_) | Expr(_) | Range(..) | Slice(_) | Paren(_) => false,
            _ => true,
        });
        visit::walk_pat(self, p)
    }

    fn visit_ty(&mut self, t: &'a Ty) {
        use TyKind::*;
        self.wrong(match &t.kind {
            FnPtr(f) => !f.generic_params.is_empty() || !matches!(f.safety, Safety::Default) || !matches!(f.ext, Extern::None),
            TraitObject(bounds, syntax) => bounds.len() != 1 || !matches!(syntax, TraitObjectSyntax::Dyn),
            // Only for parameters and results, which isn't worth telling apart here.
            ImplTrait(..) => true,
            Slice(_) | Ref(None, _) | Tup(_) | Path(..) | Paren(_) | Infer | Never | ImplicitSelf => false,
            _ => true,
        });
        visit::walk_ty(self, t)
    }

    fn visit_path_segment(&mut self, s: &'a PathSegment) {
        let name = s.ident.as_str();
        self.wrong(matches!(name, "Fn" | "FnMut" | "FnOnce" | "thread" | "{{root}}") || s.args.as_ref().is_some_and(|a| !matches!(**a, GenericArgs::AngleBracketed(_))));
        visit::walk_path_segment(self, s)
    }

    fn visit_generic_args(&mut self, args: &'a GenericArgs) {
        if let GenericArgs::AngleBracketed(a) = args {
            self.wrong(a.args.iter().any(|a| match a {
                AngleBracketedArg::Arg(a) => !matches!(a, GenericArg::Type(_)),
                AngleBracketedArg::Constraint(c) => matches!(c.kind, AssocItemConstraintKind::Equality { term: Term::Const(_) }),
            }))
        }
        visit::walk_generic_args(self, args)
    }

    fn visit_param_bound(&mut self, b: &'a GenericBound, _: BoundKind) {
        self.wrong(!matches!(b, GenericBound::Trait(t) if t.bound_generic_params.is_empty() && t.modifiers == TraitBoundModifiers::NONE));
        visit::walk_param_bound(self, b)
    }

    fn visit_generic_param(&mut self, p: &'a GenericParam) {
        self.wrong(!matches!(p.kind, GenericParamKind::Type { .. }));
        visit::walk_generic_param(self, p)
    }

    fn visit_where_predicate(&mut self, p: &'a WherePredicate) {
        self.wrong(!matches!(&p.kind, WherePredicateKind::BoundPredicate(b) if b.bound_generic_params.is_empty()));
        visit::walk_where_predicate(self, p)
    }

    fn visit_block(&mut self, b: &'a Block) {
        self.wrong(b.rules != BlockCheckMode::Default);
        visit::walk_block(self, b)
    }

    fn visit_stmt(&mut self, s: &'a Stmt) {
        self.wrong(matches!(&s.kind, StmtKind::MacCall(_)) || matches!(&s.kind, StmtKind::Let(l) if !l.attrs.is_empty()));
        visit::walk_stmt(self, s)
    }

    fn visit_arm(&mut self, a: &'a Arm) {
        self.wrong(!a.attrs.is_empty() || a.body.is_none());
        visit::walk_arm(self, a)
    }

    fn visit_param(&mut self, p: &'a Param) {
        self.wrong(!p.attrs.is_empty());
        visit::walk_param(self, p)
    }

    fn visit_field_def(&mut self, f: &'a FieldDef) {
        self.wrong(f.extras.is_some());
        visit::walk_field_def(self, f)
    }

    fn visit_variant(&mut self, v: &'a Variant) {
        self.wrong(v.disr_expr.is_some());
        visit::walk_variant(self, v)
    }

    fn visit_vis(&mut self, v: &'a Visibility) {
        self.wrong(matches!(&v.kind, VisibilityKind::Restricted { path, .. } if path.segments.len() != 1));
    }

    fn visit_fn(&mut self, kind: FnKind<'a>, _: &AttrVec, _: Span, _: NodeId) {
        if let FnKind::Fn(_, _, f) = kind {
            self.function(f)
        }
        visit::walk_fn(self, kind)
    }

    fn visit_item(&mut self, i: &'a Item) {
        use ItemKind::*;
        self.wrong(match &i.kind {
            Trait(t) => t.is_auto == IsAuto::Yes || !matches!(t.safety, Safety::Default) || !matches!(t.constness, rustc_ast::Const::No),
            Impl(i) => i.of_trait.as_ref().is_some_and(|t| !matches!(t.polarity, ImplPolarity::Positive) || !matches!(t.safety, Safety::Default)) || !matches!(i.constness, rustc_ast::Const::No),
            TyAlias(t) => !t.generics.where_clause.predicates.is_empty(),
            Use(_) | Const(_) | Fn(_) | Enum(..) | Struct(..) => false,
            _ => true,
        });
        visit::walk_item(self, i)
    }

    fn visit_assoc_item(&mut self, i: &'a AssocItem, ctxt: AssocCtxt) {
        self.wrong(!matches!(i.kind, AssocItemKind::Fn(_) | AssocItemKind::Type(_) | AssocItemKind::Const(_)));
        visit::walk_assoc_item(self, i, ctxt)
    }
}

/// The items that both languages have. Of an `impl` that isn't one of those, the functions that could be.
fn collect(items: &[Box<Item>], sess: &ParseSess, out: &mut String) {
    let text = |span: Span| sess.source_map().span_to_snippet(span).unwrap();
    let whole = |attrs: &AttrVec, span: Span| attrs.first().map_or(span, |a| a.span.to(span));
    let mut add = |item: String| {
        out.push_str(&item);
        out.push_str("\n\n")
    };
    for item in items {
        let mut found = Foreign::default();
        found.visit_item(item);
        if !found.0 {
            add(text(whole(&item.attrs, item.span)));
            continue;
        }
        let ItemKind::Impl(block) = &item.kind else { continue };
        let Some(first) = block.items.first().filter(|_| block.of_trait.is_none()) else { continue };
        let mut found = Foreign::default();
        found.visit_generics(&block.generics);
        found.visit_ty(&block.self_ty);
        let kept: Vec<String> = block.items.iter().filter(|i| {
            let mut found = Foreign::default();
            found.visit_assoc_item(i, AssocCtxt::Trait);
            !found.0
        }).map(|i| text(whole(&i.attrs, i.span))).collect();
        if !found.0 && !kept.is_empty() {
            let head = text(item.span.until(whole(&first.attrs, first.span)));
            add(format!("{head}{}\n}}", kept.join("\n\n    ")))
        }
    }
}

/// Everything from the files in `dir` and below.
pub fn write(dir: &Path, out: &mut String) {
    let mut paths: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            write(&path, out)
        } else if path.extension().is_some_and(|e| e == "rs") {
            let src = convert(&std::fs::read_to_string(&path).unwrap());
            // A file that isn't Rust any more after this is left out. Its errors aren't interesting.
            let parsed = std::panic::catch_unwind(|| {
                rustc_span::create_session_globals_then(Edition::Edition2024, &[], None, || {
                    let sess = ParseSess::new();
                    let mut kept = String::new();
                    let mut p = rustc_parse::new_parser_from_source_str(&sess, FileName::anon_source_code(&src), src, StripTokens::Nothing).ok()?;
                    let krate = p.parse_crate_mod().map_err(|e| e.cancel()).ok()?;
                    sess.dcx().has_errors().is_none().then(|| collect(&krate.items, &sess, &mut kept))?;
                    Some(kept)
                })
            });
            out.push_str(&parsed.ok().flatten().unwrap_or_default())
        }
    }
}
