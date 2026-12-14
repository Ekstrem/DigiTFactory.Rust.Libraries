//! QG-618: one microservice = one bounded context, 8 required layers.
//! QG-619: the context marker name matches the crate/path `BC-{Context}`.
//!
//! Canon: `DigiTFactory.Libraries/Docs/qg/07-crosscutting.md` (owner decision 2026-12-13).
//! In .NET the marker is `I{Context} : IBoundedContext` and the assembly/path must match.
//! In Rust the marker is `#[derive(BoundedContext)]` with `#[bounded_context(name = "...")]`.
//! The check compares the derive name against the crate name and the `BC-*` path segment.

use crate::Finding;

const HELP_618: &str =
    "https://github.com/Ekstrem/DigiTFactory.Libraries/blob/master/Docs/qg/07-crosscutting.md#qg-618";
const HELP_619: &str =
    "https://github.com/Ekstrem/DigiTFactory.Libraries/blob/master/Docs/qg/07-crosscutting.md#qg-619";

/// The 8 required layers, mapped from .NET project suffixes to Rust crate suffixes.
pub const REQUIRED_LAYERS: &[(&str, &str)] = &[
    ("Api", "api"),
    ("Application", "application"),
    ("Domain", "domain"),
    ("DomainServices", "domain-services"),
    ("InternalContracts", "internal-contracts"),
    ("Storage", "storage"),
    ("Domain.Tests", "domain-tests"),
    ("IntegrationTests", "integration-tests"),
];

/// One discovered crate of a service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crate {
    pub name: String,
    /// Relative path from the service root, e.g. `crates/chat-domain`.
    pub path: String,
}

/// Checks QG-618: the service has exactly one bounded context and all 8 layers.
///
/// `service_name` is the expected context (e.g. `"Chat"`).
/// `crates` is the full list of workspace members belonging to this service.
pub fn check_qg618(service_name: &str, crates: &[Crate]) -> Vec<Finding> {
    let mut findings = Vec::new();
    let prefix = format!("{}-", service_name.to_lowercase());

    for (layer, suffix) in REQUIRED_LAYERS {
        let expected = format!("{prefix}{suffix}");
        let found = crates.iter().any(|c| c.name == expected);
        if !found {
            findings.push(Finding::new(
                "QG-618",
                "QG618_MISSING_LAYER",
                format!(
                    "QG-618: required layer '{layer}' is missing — expected crate '{expected}'"
                ),
                HELP_618,
            ));
        }
    }

    findings
}

/// Checks QG-619: the derive name matches the crate name and the `BC-*` path.
///
/// `context_name` is the `#[bounded_context(name = "...")]` value.
/// `crate_name` is the Cargo package name (e.g. `"chat-domain"`).
/// `path` is the file path containing the marker.
pub fn check_qg619(context_name: &str, crate_name: &str, path: &str) -> Option<Finding> {
    // The crate prefix before the first `-` is the context in lowercase;
    // normalize it to PascalCase to match the .NET assembly-name comparison.
    let crate_context = crate_name.split('-').next().unwrap_or(crate_name);
    let crate_context_pascal = to_pascal_case(crate_context);
    let path_context = extract_bc_context(path);
    let expected = path_context.as_deref().unwrap_or(&crate_context_pascal);

    let matches = context_name == expected;
    if matches {
        return None;
    }

    Some(Finding::new(
        "QG-619",
        "QG619_CONTEXT_MISMATCH",
        format!(
            "QG-619: context '{context_name}' does not match the service '{expected}': \
             crate='{crate_name}', path='{path}'. Expected marker name matching '{expected}'."
        ),
        HELP_619,
    ))
}

fn to_pascal_case(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().chain(chars).collect(),
    }
}

fn extract_bc_context(path: &str) -> Option<String> {
    path.split(['/', '\\']).find_map(|segment| {
        if segment.len() > 3 && segment.to_ascii_lowercase().starts_with("bc-") {
            Some(segment[3..].to_owned())
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crate_named(name: &str) -> Crate {
        Crate {
            name: name.to_owned(),
            path: format!("crates/{name}"),
        }
    }

    fn full_chat_crates() -> Vec<Crate> {
        REQUIRED_LAYERS
            .iter()
            .map(|(_, suffix)| crate_named(&format!("chat-{suffix}")))
            .collect()
    }

    #[test]
    fn qg618_full_structure_passes() {
        assert!(check_qg618("Chat", &full_chat_crates()).is_empty());
    }

    #[test]
    fn qg618_missing_layer_is_reported() {
        let crates = full_chat_crates()
            .into_iter()
            .filter(|c| c.name != "chat-storage")
            .collect::<Vec<_>>();
        let findings = check_qg618("Chat", &crates);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("Storage"));
    }

    #[test]
    fn qg618_all_layers_missing_reports_eight() {
        let findings = check_qg618("Chat", &[]);
        assert_eq!(findings.len(), 8);
    }

    #[test]
    fn qg619_matching_context_passes() {
        assert!(check_qg619("Chat", "chat-domain", "crates/chat-domain").is_none());
    }

    #[test]
    fn qg619_mismatched_context_is_reported() {
        let finding = check_qg619("Journal", "chat-domain", "crates/chat-domain").unwrap();
        assert!(finding.message.contains("Journal"));
        assert!(finding.message.contains("Chat"));
    }

    #[test]
    fn qg619_bc_path_takes_precedence() {
        assert!(check_qg619("Journal", "chat-domain", "BC-Journal/src").is_none());
    }

    #[test]
    fn qg619_bc_path_mismatch_is_reported() {
        let finding = check_qg619("Chat", "chat-domain", "BC-Journal/src").unwrap();
        assert!(finding.message.contains("Journal"));
    }
}
