//! Context and utility verbs: context, doctor, pin, service-brief,
//! critique-storage, architecture-compact, architecture-lookup, signals, serve-question.
//! Each verb is `run(args, io) -> exit code`.

pub mod jsp;
pub mod util;
pub mod url;
pub mod http;
pub mod provider;
pub mod hook_markers;
pub mod hook_wiring;
pub mod hermes;
pub mod target_args;
pub mod target_slug;
pub mod service_briefs;
pub mod artifact_schema;
pub mod context;
pub mod staleness;
pub mod staleness_notice;
pub mod context_cli;
pub mod pin;

pub use context_cli::run as run_context;
pub use pin::run as run_pin;
pub mod critique_storage;
pub mod service_brief_cli;
pub use critique_storage::run as run_critique_storage;
pub use critique_storage::run_audit as run_audit_storage;
pub use service_brief_cli::run as run_service_brief;
pub mod signals;
pub use signals::run as run_signals;
pub mod architecture_parser;
pub mod architecture_map;
pub mod architecture_compact;
pub mod architecture_lookup;
pub mod staleness_deep;
pub mod doctor;
pub use doctor::run as run_doctor;
pub use architecture_compact::run as run_architecture_compact;
pub use architecture_lookup::run as run_architecture_lookup;
pub mod channel;
pub mod question_page;
pub mod serve_question;
pub use serve_question::run as run_serve_question;
