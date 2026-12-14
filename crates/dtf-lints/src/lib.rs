//! DTF Quality Gates for Rust.
//!
//! Each module ports one rule from the .NET canon (`DigiTFactory.Libraries/Docs/qg/`).
//! Rule IDs keep the canonical `QG-NNN` numbering so that services, reviews and
//! the `edm-rust` skill refer to the same contract on both platforms.

pub mod api;
pub mod dependencies;
pub mod structure;

pub use api::{check_qg401, check_qg402, check_qg410, QG410Violation, RouteKind};
pub use dependencies::{check_qg001, check_qg107, check_qg502, Dependency};
pub use structure::{check_qg618, check_qg619};

/// One finding of a Quality Gate check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Canonical rule id, e.g. `QG-410`.
    pub rule: &'static str,
    /// Machine-readable violation kind.
    pub code: &'static str,
    /// Human-readable explanation, mirroring the .NET diagnostic message.
    pub message: String,
    /// Stable help link to the rule in the canon.
    pub help: &'static str,
}

impl Finding {
    pub(crate) fn new(
        rule: &'static str,
        code: &'static str,
        message: impl Into<String>,
        help: &'static str,
    ) -> Self {
        Self {
            rule,
            code,
            message: message.into(),
            help,
        }
    }
}
