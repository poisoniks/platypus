//! impeccable-hook: the design hook verbs (`hook`, `hook-before-edit`,
//! `hooks` / `hook-admin`), ported from `skill/scripts/hook.mjs`,
//! `hook-before-edit.mjs`, `hook-admin.mjs`, and `hook-lib.mjs`.

pub mod admin;
pub mod before_edit;
pub mod hook;
pub mod hook_claim;
pub mod hook_lib;
pub mod hook_sessions;
mod stop_baseline;
pub mod util;

use impeccable_common::Io;

pub use hook_lib::Runtime;

fn runtime(io: &Io) -> Runtime {
    let cwd = io.cwd.to_string_lossy().into_owned();
    let provider = impeccable_context::provider::detect(&io.env, &cwd);
    Runtime::new(
        cwd,
        io.env.clone(),
        provider.command,
        &provider.self_raw,
    )
}

/// `impeccable hook` (PostToolUse per-edit pass + Stop deep pass). Exit 0.
pub fn run_hook(_args: &[String], io: &mut Io) -> i32 {
    run_hook_with_pack(_args, io, None)
}

/// Run with build-supplied rule pack hooks.
pub fn run_hook_with_pack(
    _args: &[String],
    io: &mut Io,
    rule_pack: Option<&'static dyn impeccable_core::rule_pack::RulePack>,
) -> i32 {
    run_hook_with_session_lines(io, rule_pack, &mut |_| {})
}

/// Session-start extension, called only after the design hook's existing consent gate.
pub fn run_hook_with_session_lines(
    io: &mut Io,
    rule_pack: Option<&'static dyn impeccable_core::rule_pack::RulePack>,
    lines: &mut dyn FnMut(&mut Io),
) -> i32 {
    let stdin = io.stdin().to_string();
    let mut rt = runtime(io);
    rt.rule_pack = rule_pack;
    hook::run_with_session_lines(&rt, &stdin, io, lines)
}

/// `impeccable hook-before-edit` (the retired Cursor preToolUse gate, kept
/// for manifests not yet migrated to the post-edit hook). Exit 0.
pub fn run_hook_before_edit(_args: &[String], io: &mut Io) -> i32 {
    run_hook_before_edit_with_pack(_args, io, None)
}

/// Run with build-supplied rule pack hooks.
pub fn run_hook_before_edit_with_pack(
    _args: &[String],
    io: &mut Io,
    rule_pack: Option<&'static dyn impeccable_core::rule_pack::RulePack>,
) -> i32 {
    let stdin = io.stdin().to_string();
    let mut rt = runtime(io);
    rt.rule_pack = rule_pack;
    before_edit::run(&rt, &stdin, io)
}

/// `impeccable hooks <action> [args]` (hook-admin.mjs).
pub fn run_hook_admin(args: &[String], io: &mut Io) -> i32 {
    let rt = runtime(io);
    admin::run(&rt, args, io)
}

/// Context entry point with consent-gated hook maintenance.
pub fn run_context(args: &[String], io: &mut Io) -> i32 {
    let rt = runtime(io);
    impeccable_context::context_cli::run_with_hook_repair(args, io, &mut |root| admin::repair_for_context(&rt, root))
}
