use rustc_ast::tokenstream::TokenStream;
use rustc_ast::{self as ast, token};
use rustc_expand::base::{DummyResult, ExpandResult, ExtCtxt, MacEager, MacroExpanderResult};
use rustc_span::{ErrorGuaranteed, Span, sym};
use thin_vec::thin_vec;

const EXPECTED_ASSIGN: &str = "expected `place = value` in `write_place!`";

/// Expands `write_place!($place = $value)` to:
/// `$crate::ops::place::WritePlace::write_place(k#raw_handle($place), ($value))`.
///
/// Function call argument evaluation evaluates the place handle first and `$value` second.
/// This cannot be a declarative macro because `=` is not in the follow set of `:expr`; the `=`
/// syntax is kept intentionally so callers can later strip `write_place!(...)` mechanically.
pub(crate) fn expand_write_place<'cx>(
    cx: &'cx mut ExtCtxt<'_>,
    sp: Span,
    tts: TokenStream,
) -> MacroExpanderResult<'cx> {
    let (place, value) = match parse_write_place(cx, sp, tts) {
        Ok(parsed) => parsed,
        Err(guar) => return ExpandResult::Ready(DummyResult::any(sp, guar)),
    };

    let def_sp = cx.with_def_site_ctxt(sp);
    let place_sp = cx.with_def_site_ctxt(place.span);
    let raw_handle = cx.expr(place_sp, ast::ExprKind::RawHandle(place));
    // Wrap `value` in a synthetic paren so it is visited as a regular expression rather than a
    // `Call` argument (`OptExpr`), preserving `stmt_expr_attributes`/`#[cfg]` gating and avoiding
    // "around function argument" unused-delimiter lints.
    let value = cx.expr_paren(cx.with_def_site_ctxt(value.span), value);
    let path = cx.std_path(def_sp, &[sym::ops, sym::place, sym::WritePlace, sym::write_place]);
    let expr = cx.expr_call_global(def_sp, path, thin_vec![raw_handle, value]);
    ExpandResult::Ready(MacEager::expr(expr))
}

fn parse_write_place(
    cx: &ExtCtxt<'_>,
    sp: Span,
    tts: TokenStream,
) -> Result<(Box<ast::Expr>, Box<ast::Expr>), ErrorGuaranteed> {
    let mut parser = cx.new_parser_from_tts(tts);

    // Guard empty input explicitly so we report at `sp` instead of `Eof`'s `DUMMY_SP`.
    if parser.token == token::Eof {
        return Err(cx.dcx().span_err(sp, EXPECTED_ASSIGN));
    }

    let err_count_before = cx.dcx().err_count();
    let expr = parser.parse_expr().map_err(|err| err.emit_err())?;
    if let ast::ExprKind::Err(guar) = expr.kind {
        return Err(guar);
    }
    // Bail out if `parse_expr` recovered from a syntax error while still returning `Ok`.
    if cx.dcx().err_count() > err_count_before
        && let Some(guar) = cx.dcx().has_errors()
    {
        return Err(guar);
    }
    if parser.token != token::Eof {
        parser.unexpected().map_err(|err| err.emit_err())?;
    }

    match expr.kind {
        ast::ExprKind::Assign(place, value, _) => Ok((place, value)),
        _ => Err(cx.dcx().span_err(sp, EXPECTED_ASSIGN)),
    }
}
