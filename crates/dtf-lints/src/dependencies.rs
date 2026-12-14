//! QG-001: Domain depends only on the seedworks crate.
//! QG-107: DomainServices depends only on Domain + InternalContracts.
//! QG-502: InternalContracts depends on none of Api/Application/Storage.
//!
//! Canon: `DigiTFactory.Libraries/Docs/qg/01-domain.md`, `02-domainservices.md`,
//! `06-internalcontracts.md`.
//!
//! The caller provides the dependency list (from `cargo metadata` or a manifest
//! parser). This module only evaluates the rules.

use crate::Finding;

const HELP: &str =
    "https://github.com/Ekstrem/DigiTFactory.Libraries/blob/master/Docs/qg/01-domain.md";

/// A dependency edge: `from` crate depends on `to` crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    pub from: String,
    pub to: String,
}

/// QG-001: domain crate must depend only on the seedworks crate.
///
/// `domain_crate` is e.g. `"chat-domain"`. `seedworks` is e.g. `"dtf-seedworks"`.
pub fn check_qg001(domain_crate: &str, seedworks: &str, deps: &[Dependency]) -> Vec<Finding> {
    let forbidden = deps
        .iter()
        .filter(|d| d.from == domain_crate && d.to != seedworks)
        .collect::<Vec<_>>();

    forbidden
        .into_iter()
        .map(|d| {
            Finding::new(
                "QG-001",
                "QG001_FORBIDDEN_DEPENDENCY",
                format!(
                    "QG-001: domain crate '{domain_crate}' depends on '{}' — only '{seedworks}' is allowed",
                    d.to
                ),
                HELP,
            )
        })
        .collect()
}

/// QG-107: DomainServices depends only on Domain + InternalContracts.
pub fn check_qg107(
    domainservices_crate: &str,
    domain_crate: &str,
    internal_contracts_crate: &str,
    deps: &[Dependency],
) -> Vec<Finding> {
    let allowed = [domain_crate, internal_contracts_crate];
    let forbidden = deps
        .iter()
        .filter(|d| d.from == domainservices_crate && !allowed.contains(&d.to.as_str()))
        .collect::<Vec<_>>();

    forbidden
        .into_iter()
        .map(|d| {
            Finding::new(
                "QG-107",
                "QG107_FORBIDDEN_DEPENDENCY",
                format!(
                    "QG-107: domainservices crate '{domainservices_crate}' depends on '{}' — only '{domain_crate}' and '{internal_contracts_crate}' are allowed",
                    d.to
                ),
                "https://github.com/Ekstrem/DigiTFactory.Libraries/blob/master/Docs/qg/02-domainservices.md",
            )
        })
        .collect()
}

/// QG-502: InternalContracts must not depend on Api/Application/Storage.
pub fn check_qg502(
    internal_contracts_crate: &str,
    api_crate: &str,
    application_crate: &str,
    storage_crate: &str,
    deps: &[Dependency],
) -> Vec<Finding> {
    let forbidden = [api_crate, application_crate, storage_crate];
    let violations = deps
        .iter()
        .filter(|d| d.from == internal_contracts_crate && forbidden.contains(&d.to.as_str()))
        .collect::<Vec<_>>();

    violations
        .into_iter()
        .map(|d| {
            Finding::new(
                "QG-502",
                "QG502_FORBIDDEN_DEPENDENCY",
                format!(
                    "QG-502: internal-contracts crate '{internal_contracts_crate}' depends on '{}' — this direction is forbidden",
                    d.to
                ),
                "https://github.com/Ekstrem/DigiTFactory.Libraries/blob/master/Docs/qg/06-internalcontracts.md",
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dep(from: &str, to: &str) -> Dependency {
        Dependency {
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    #[test]
    fn qg001_clean_domain_passes() {
        let deps = [dep("chat-domain", "dtf-seedworks")];
        assert!(check_qg001("chat-domain", "dtf-seedworks", &deps).is_empty());
    }

    #[test]
    fn qg001_extra_dependency_is_reported() {
        let deps = [
            dep("chat-domain", "dtf-seedworks"),
            dep("chat-domain", "tokio"),
        ];
        let findings = check_qg001("chat-domain", "dtf-seedworks", &deps);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("tokio"));
    }

    #[test]
    fn qg107_clean_passes() {
        let deps = [
            dep("chat-domain-services", "chat-domain"),
            dep("chat-domain-services", "chat-internal-contracts"),
        ];
        assert!(check_qg107(
            "chat-domain-services",
            "chat-domain",
            "chat-internal-contracts",
            &deps
        )
        .is_empty());
    }

    #[test]
    fn qg107_forbidden_dependency_is_reported() {
        let deps = [
            dep("chat-domain-services", "chat-domain"),
            dep("chat-domain-services", "chat-storage"),
        ];
        let findings = check_qg107(
            "chat-domain-services",
            "chat-domain",
            "chat-internal-contracts",
            &deps,
        );
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("chat-storage"));
    }

    #[test]
    fn qg502_clean_passes() {
        let deps = [dep("chat-internal-contracts", "dtf-seedworks")];
        assert!(check_qg502(
            "chat-internal-contracts",
            "chat-api",
            "chat-application",
            "chat-storage",
            &deps
        )
        .is_empty());
    }

    #[test]
    fn qg502_forbidden_direction_is_reported() {
        let deps = [dep("chat-internal-contracts", "chat-api")];
        let findings = check_qg502(
            "chat-internal-contracts",
            "chat-api",
            "chat-application",
            "chat-storage",
            &deps,
        );
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("chat-api"));
    }
}
