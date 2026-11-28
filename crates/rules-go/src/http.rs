//! What the rules about `net/http` handlers share: response writers and status codes.

use tx0_go::kind::NAME;
use tx0_syntax::SyntaxNode;

use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{int_value, unparen};

/// The status codes that `net/http` names, by the name of their constant.
const STATUS: [(&[u8], u64); 62] = [
    (b"StatusContinue", 100),
    (b"StatusSwitchingProtocols", 101),
    (b"StatusProcessing", 102),
    (b"StatusEarlyHints", 103),
    (b"StatusOK", 200),
    (b"StatusCreated", 201),
    (b"StatusAccepted", 202),
    (b"StatusNonAuthoritativeInfo", 203),
    (b"StatusNoContent", 204),
    (b"StatusResetContent", 205),
    (b"StatusPartialContent", 206),
    (b"StatusMultiStatus", 207),
    (b"StatusAlreadyReported", 208),
    (b"StatusIMUsed", 226),
    (b"StatusMultipleChoices", 300),
    (b"StatusMovedPermanently", 301),
    (b"StatusFound", 302),
    (b"StatusSeeOther", 303),
    (b"StatusNotModified", 304),
    (b"StatusUseProxy", 305),
    (b"StatusTemporaryRedirect", 307),
    (b"StatusPermanentRedirect", 308),
    (b"StatusBadRequest", 400),
    (b"StatusUnauthorized", 401),
    (b"StatusPaymentRequired", 402),
    (b"StatusForbidden", 403),
    (b"StatusNotFound", 404),
    (b"StatusMethodNotAllowed", 405),
    (b"StatusNotAcceptable", 406),
    (b"StatusProxyAuthRequired", 407),
    (b"StatusRequestTimeout", 408),
    (b"StatusConflict", 409),
    (b"StatusGone", 410),
    (b"StatusLengthRequired", 411),
    (b"StatusPreconditionFailed", 412),
    (b"StatusRequestEntityTooLarge", 413),
    (b"StatusRequestURITooLong", 414),
    (b"StatusUnsupportedMediaType", 415),
    (b"StatusRequestedRangeNotSatisfiable", 416),
    (b"StatusExpectationFailed", 417),
    (b"StatusTeapot", 418),
    (b"StatusMisdirectedRequest", 421),
    (b"StatusUnprocessableEntity", 422),
    (b"StatusLocked", 423),
    (b"StatusFailedDependency", 424),
    (b"StatusTooEarly", 425),
    (b"StatusUpgradeRequired", 426),
    (b"StatusPreconditionRequired", 428),
    (b"StatusTooManyRequests", 429),
    (b"StatusRequestHeaderFieldsTooLarge", 431),
    (b"StatusUnavailableForLegalReasons", 451),
    (b"StatusInternalServerError", 500),
    (b"StatusNotImplemented", 501),
    (b"StatusBadGateway", 502),
    (b"StatusServiceUnavailable", 503),
    (b"StatusGatewayTimeout", 504),
    (b"StatusHTTPVersionNotSupported", 505),
    (b"StatusVariantAlsoNegotiates", 506),
    (b"StatusInsufficientStorage", 507),
    (b"StatusLoopDetected", 508),
    (b"StatusNotExtended", 510),
    (b"StatusNetworkAuthenticationRequired", 511),
];

/// The status code that an expression gives: an integer literal or a `Status` constant of
/// `net/http`, resolved through the imports.
pub(crate) fn status_code(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<u64> {
    let expr = unparen(expr);
    if let Some(value) = int_value(expr) {
        return Some(value);
    }
    let (b"net/http", name) = scopes.imported(expr)? else { return None };
    STATUS.iter().find(|(n, _)| *n == name).map(|(_, code)| *code)
}

/// Whether a name refers to a parameter declared as `http.ResponseWriter`.
pub(crate) fn response_writer(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let name = unparen(name);
    if name.kind() != NAME {
        return false;
    }
    let Target::Decl(Decl { kind: DeclKind::Param, ty: Some(ty), .. }) = scopes.resolve(name) else {
        return false;
    };
    scopes.imported(ty) == Some((b"net/http", b"ResponseWriter"))
}

/// Whether a name refers to a parameter declared as `*http.Request`.
pub(crate) fn request_param(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let name = unparen(name);
    if name.kind() != NAME {
        return false;
    }
    let Target::Decl(Decl { kind: DeclKind::Param, ty: Some(ty), .. }) = scopes.resolve(name) else {
        return false;
    };
    ty.kind() == tx0_go::kind::POINTER_TYPE
        && ty.first_child().is_some_and(|t| scopes.imported(t) == Some((b"net/http", b"Request")))
}
