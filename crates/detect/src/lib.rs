//! impeccable-detect: `impeccable detect` orchestration and the text/pattern
//! engine, plus ignore management and skill-installer CLI dispatch.

pub mod changed;
pub mod cli;
pub mod config;
pub mod design_system;
pub mod detect_text;
pub mod engines;
pub mod file_system;
pub mod github_annotations;
pub mod ignores;
pub mod jsp;
pub mod list_rules;
pub mod profiler;
pub mod project_tokens;
pub mod regex_matchers;
pub mod sarif;
pub mod skills;
pub mod unused_ignores;
pub mod util;

use impeccable_common::Io;

pub use engines::ScanOptions;

/// `impeccable detect [args]` (`detectCli`). Returns the exit code.
pub fn run_detect(args: &[String], io: &mut Io) -> i32 {
    cli::run_detect(args, io)
}

/// `impeccable ignores [args]`.
pub fn run_ignores(args: &[String], io: &mut Io) -> i32 {
    ignores::run(args, io)
}

/// `impeccable skills [args]` and the top-level `help|install|link|update|check`.
pub fn run_skills(args: &[String], io: &mut Io) -> i32 {
    skills::run(args, io)
}

/// JS: cli.js#looksLikeDetectTarget
pub fn looks_like_detect_target(arg: &str, cwd: &str) -> bool {
    let is_flag = arg.starts_with('-');
    let is_path_shaped = arg.contains('/') || arg.contains('\\') || arg.contains('.');
    let is_existing = util::exists(&jsp::resolve(cwd, &[arg]));
    is_flag || is_path_shaped || is_existing
}

/// The root `impeccable --help` text (`cli.js`).
pub const ROOT_USAGE: &str = "Impeccable: the bar for what you ship when you build with AI agents.

Usage: impeccable <command> [options]

Commands:
  detect [file-or-dir...]          Scan files for anti-patterns and quality issues
  ignores                          Manage detector ignore rules, files, and values
  help                             List all available skills and commands
  install                          Install impeccable skills into your project or global harness
  link                             Symlink skills from a local checkout or submodule
  update                           Update skills to the latest version
  check                            Check if skill updates are available
  context                          Read project context
  foundations [path]               Check which product foundations this project has in place

Options:
  --help       Show this help message
  --version    Show version number

Compatibility:
  impeccable skills <command>       Legacy namespace; still supported.
";

/// The `impeccable init` mistake message (`cli.js`).
pub const INIT_MESSAGE: &str = "\"init\" is not a CLI command. Type /impeccable init in your AI coding agent's chat (Claude Code, Cursor, Codex, ...), not in this terminal.\n";
