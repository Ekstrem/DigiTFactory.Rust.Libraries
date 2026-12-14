//! QG-410: REST surface is split into a command and a query endpoint tree.
//!
//! Canon: `DigiTFactory.Libraries/Docs/qg/05-api.md#qg-410` (owner decision 2026-12-08,
//! CEQRS load balancing). A load balancer routes `/api/command` to write nodes and
//! `/api/query` to read replicas without inspecting the request body, so the split must
//! be visible in the route tree alone.
//!
//! The .NET analyzer checks controller *class names* (`CommandController`/`QueryController`).
//! Axum has no controller classes: a `Router` is a flat set of `(path, method)` pairs.
//! The rule is therefore ported onto what the load balancer actually sees — the path
//! prefix and the HTTP method — rather than onto a naming convention that has no
//! Rust counterpart.

use crate::Finding;

/// Base path every command route must live under.
pub const COMMAND_PREFIX: &str = "/api/command";
/// Base path every query route must live under.
pub const QUERY_PREFIX: &str = "/api/query";
/// Internal routes are exempt, mirroring the `Internal*Controller` exception.
pub const INTERNAL_PREFIX: &str = "/api/internal";
/// QG-402: canonical route prefix (optional, 🟡).
pub const V1_PREFIX: &str = "/api/v1/";

const HELP: &str =
    "https://github.com/Ekstrem/DigiTFactory.Libraries/blob/master/Docs/qg/05-api.md#qg-410";

/// What a route is allowed to do under each tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteKind {
    /// Mutating endpoint: POST under `/api/command`.
    Command,
    /// Reading endpoint: GET under `/api/query`.
    Query,
    /// Explicitly exempt: health probes and `Internal*` surface.
    Exempt,
}

/// A single `(method, path)` pair as registered on an Axum `Router`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub method: &'static str,
    pub path: String,
}

/// How a registered route violates QG-410.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QG410Violation {
    /// A mutating method (POST/PUT/DELETE/PATCH) registered outside `/api/command`.
    MutatingOutsideCommandTree,
    /// A GET registered outside `/api/query`.
    ReadOutsideQueryTree,
    /// A method not permitted on a command tree (only POST is allowed).
    NonPostOnCommandTree,
    /// A method not permitted on a query tree (only GET is allowed).
    NonGetOnQueryTree,
    /// QG-401 (folded into 410 by the .NET fix `bb3c4d6`): PUT/DELETE/PATCH are never used.
    ForbiddenMethod,
}

impl QG410Violation {
    fn code(self) -> &'static str {
        match self {
            Self::MutatingOutsideCommandTree => "QG410_MUTATING_OUTSIDE_COMMAND",
            Self::ReadOutsideQueryTree => "QG410_READ_OUTSIDE_QUERY",
            Self::NonPostOnCommandTree => "QG410_NON_POST_ON_COMMAND",
            Self::NonGetOnQueryTree => "QG410_NON_GET_ON_QUERY",
            Self::ForbiddenMethod => "QG410_FORBIDDEN_METHOD",
        }
    }
}

/// Checks the routes of one Axum `Router` against QG-410.
///
/// Returns every violation; an empty vector means the surface conforms.
/// Routes under [`INTERNAL_PREFIX`] and `/health` are exempt.
pub fn check_qg410(routes: &[Route]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for route in routes {
        if classify(route) == Some(RouteKind::Exempt) {
            continue;
        }
        let violation = violation_of(route).or_else(|| outside_tree(route));
        let Some(violation) = violation else {
            continue;
        };
        findings.push(Finding::new(
            "QG-410",
            violation.code(),
            format!(
                "Route {} {} does not conform to QG-410: mutating endpoints are POST under \
                 `{COMMAND_PREFIX}`, read endpoints are GET under `{QUERY_PREFIX}`; \
                 everything else must live under `{INTERNAL_PREFIX}`",
                route.method, route.path
            ),
            HELP,
        ));
    }
    findings
}

/// Classifies a route by the tree it belongs to. `None` means it matches no tree.
pub fn classify(route: &Route) -> Option<RouteKind> {
    let path = normalize(&route.path);
    if path == "/health" || is_under(&path, INTERNAL_PREFIX) {
        return Some(RouteKind::Exempt);
    }
    if is_under(&path, COMMAND_PREFIX) {
        Some(RouteKind::Command)
    } else if is_under(&path, QUERY_PREFIX) {
        Some(RouteKind::Query)
    } else {
        None
    }
}

/// Returns the violation for a route that matches neither tree.
pub fn outside_tree(route: &Route) -> Option<QG410Violation> {
    if classify(route).is_some() {
        return None;
    }
    let method = route.method.to_ascii_uppercase();
    match method.as_str() {
        "GET" => Some(QG410Violation::ReadOutsideQueryTree),
        _ => Some(QG410Violation::MutatingOutsideCommandTree),
    }
}

fn violation_of(route: &Route) -> Option<QG410Violation> {
    let method = route.method.to_ascii_uppercase();
    if matches!(method.as_str(), "PUT" | "DELETE" | "PATCH") {
        return Some(QG410Violation::ForbiddenMethod);
    }
    let kind = classify(route)?;
    match (kind, method.as_str()) {
        (RouteKind::Exempt, _) => None,
        (RouteKind::Command, "POST") => None,
        (RouteKind::Command, _) => Some(QG410Violation::NonPostOnCommandTree),
        (RouteKind::Query, "GET") => None,
        (RouteKind::Query, _) => Some(QG410Violation::NonGetOnQueryTree),
    }
}

/// True when `path` equals `prefix` or continues with a `/` segment boundary.
fn is_under(path: &str, prefix: &str) -> bool {
    path == prefix
        || path
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn normalize(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        "/".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// QG-401: no PUT/DELETE/PATCH anywhere.
pub fn check_qg401(routes: &[Route]) -> Vec<Finding> {
    routes
        .iter()
        .filter(|r| {
            matches!(
                r.method.to_ascii_uppercase().as_str(),
                "PUT" | "DELETE" | "PATCH"
            )
        })
        .map(|r| {
            Finding::new(
                "QG-401",
                "QG401_FORBIDDEN_METHOD",
                format!("QG-401: method {} is forbidden on route '{}'", r.method, r.path),
                "https://github.com/Ekstrem/DigiTFactory.Libraries/blob/master/Docs/qg/05-api.md#qg-401",
            )
        })
        .collect()
}

/// QG-402: canonical prefix `/api/v1/` (🟡 optional).
pub fn check_qg402(routes: &[Route]) -> Vec<Finding> {
    routes
        .iter()
        .filter(|r| !r.path.starts_with(V1_PREFIX))
        .map(|r| {
            Finding::new(
                "QG-402",
                "QG402_MISSING_V1_PREFIX",
                format!("QG-402: route '{}' lacks the canonical `{V1_PREFIX}` prefix", r.path),
                "https://github.com/Ekstrem/DigiTFactory.Libraries/blob/master/Docs/qg/05-api.md#qg-402",
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(path: &str) -> Route {
        Route {
            method: "GET",
            path: path.to_owned(),
        }
    }

    fn post(path: &str) -> Route {
        Route {
            method: "POST",
            path: path.to_owned(),
        }
    }

    fn raw(method: &'static str, path: &str) -> Route {
        Route {
            method,
            path: path.to_owned(),
        }
    }

    /// Mirrors `CommandController_IsAllowed`: a POST command route is clean.
    #[test]
    fn command_route_is_allowed() {
        assert!(check_qg410(&[post("/api/command/journal/entry")]).is_empty());
    }

    /// Mirrors `QueryController_IsAllowed`: a GET query route is clean.
    #[test]
    fn query_route_is_allowed() {
        assert!(check_qg410(&[get("/api/query/journal/entries")]).is_empty());
    }

    /// Mirrors `InternalController_IsAllowed`: internal surface is exempt.
    #[test]
    fn internal_route_is_allowed() {
        assert!(check_qg410(&[post("/api/internal/journal/rebuild")]).is_empty());
        assert!(check_qg410(&[get("/api/internal/diagnostics")]).is_empty());
    }

    /// Mirrors `ContextNamedController_IsReported`: a resource-named surface
    /// (the current Chat.Rust `/messages/...` layout) is reported.
    #[test]
    fn resource_named_route_is_reported() {
        let findings = check_qg410(&[post("/messages/send")]);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "QG-410");
        assert!(findings[0].message.contains("/messages/send"));
        assert!(findings[0].help.ends_with("#qg-410"));
    }

    /// Mirrors `PrivacyController_IsReported`.
    #[test]
    fn privacy_route_is_reported() {
        let findings = check_qg410(&[get("/privacy/settings")]);
        assert_eq!(findings.len(), 1);
    }

    /// Health probe is infrastructure, not a query; it is exempt like `Program`.
    #[test]
    fn health_route_is_exempt() {
        assert!(check_qg410(&[get("/health")]).is_empty());
        assert!(check_qg410(&[get("/health/")]).is_empty());
    }

    /// A GET under the command tree would defeat prefix-based load balancing.
    #[test]
    fn get_on_command_tree_is_reported() {
        let findings = check_qg410(&[get("/api/command/journal/entry")]);
        assert_eq!(findings[0].code, "QG410_NON_POST_ON_COMMAND");
    }

    /// A POST under the query tree would defeat prefix-based load balancing.
    #[test]
    fn post_on_query_tree_is_reported() {
        let findings = check_qg410(&[post("/api/query/journal/entries")]);
        assert_eq!(findings[0].code, "QG410_NON_GET_ON_QUERY");
    }

    /// PUT/DELETE/PATCH are rejected everywhere (QG-401 folded in by `bb3c4d6`).
    #[test]
    fn put_and_delete_are_reported_everywhere() {
        for route in [
            raw("PUT", "/api/command/journal/entry"),
            raw("DELETE", "/api/command/journal/entry"),
            raw("PATCH", "/api/command/journal/entry"),
            raw("DELETE", "/api/query/journal/entries"),
            raw("PUT", "/messages/send"),
        ] {
            let findings = check_qg410(std::slice::from_ref(&route));
            assert_eq!(findings[0].code, "QG410_FORBIDDEN_METHOD", "{route:?}");
        }
    }

    /// A realistic mixed surface yields one finding per offending route only.
    #[test]
    fn mixed_surface_reports_each_offender_once() {
        let findings = check_qg410(&[
            post("/api/command/messages/send"),
            get("/api/query/messages/inbox"),
            post("/messages/{id}/read"),
            get("/messages/search"),
            get("/health"),
        ]);
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].code, "QG410_MUTATING_OUTSIDE_COMMAND");
        assert_eq!(findings[1].code, "QG410_READ_OUTSIDE_QUERY");
    }

    /// Prefix matching is segment-aware: `/api/commandx` is not the command tree.
    #[test]
    fn prefix_match_is_segment_aware() {
        assert_eq!(classify(&post("/api/commandx")), None);
        assert_eq!(classify(&post("/api/queries")), None);
        assert_eq!(classify(&post("/api/command")), Some(RouteKind::Command));
    }

    /// The current Chat.Rust router is a concrete negative fixture.
    #[test]
    fn chat_rust_current_router_violates_qg410() {
        let routes = [
            post("/messages/send"),
            post("/messages/{id}/attachments"),
            post("/messages/{id}/read"),
            get("/messages/inbox"),
            get("/messages/read-cursor"),
            get("/messages/recent"),
            get("/messages/search"),
            get("/messages/last-timestamp"),
            get("/health"),
        ];
        let findings = check_qg410(&routes);
        assert_eq!(findings.len(), 8, "every /messages route must be reported");
    }

    #[test]
    fn qg401_clean_routes_pass() {
        let routes = [
            post("/api/command/send"),
            get("/api/query/inbox"),
            get("/health"),
        ];
        assert!(check_qg401(&routes).is_empty());
    }

    #[test]
    fn qg401_forbidden_methods_are_reported() {
        let routes = [
            raw("PUT", "/api/command/send"),
            raw("DELETE", "/api/command/send"),
            raw("PATCH", "/api/command/send"),
            raw("PUT", "/api/query/inbox"),
        ];
        let findings = check_qg401(&routes);
        assert_eq!(findings.len(), 4);
        assert!(findings.iter().all(|f| f.rule == "QG-401"));
    }

    #[test]
    fn qg402_v1_prefix_passes() {
        let routes = [post("/api/v1/command/send"), get("/api/v1/query/inbox")];
        assert!(check_qg402(&routes).is_empty());
    }

    #[test]
    fn qg402_missing_v1_prefix_is_reported() {
        let routes = [post("/api/command/send"), get("/api/query/inbox")];
        let findings = check_qg402(&routes);
        assert_eq!(findings.len(), 2);
        assert!(findings.iter().all(|f| f.rule == "QG-402"));
    }
}
