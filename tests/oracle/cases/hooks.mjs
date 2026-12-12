/**
 * `platypus hook`, `hook-before-edit`, `hook-admin` corpus.
 * Workspace: hook-project (package.json, SYSTEM.md, backend .ts/.sql/.env.example
 * files plus UI files for skip checks); hook-umbrella (a plain folder holding
 * the projects site/ and app/, for Stop from a cwd above them). Multi-step cases
 * share one staged workspace so the session cache carries between steps.
 */

import fs from 'node:fs';

const WS = '<WS>';
const CACHE_FILES = ['.platypus/**', '.claude/settings.local.json', '.codex/hooks.json', '.cursor/hooks.json', '.github/hooks/platypus.json'];
const IMMEDIATE_SQL_TS = 'import { Pool } from "pg";\nconst pool = new Pool();\nexport async function load(id: string) {\n  return pool.query(`SELECT id FROM orders WHERE id = \'${id}\'`);\n}\n';
const DEEP_LOG_TS = 'export function logOrder(id: string) {\n  console.log("order", id);\n}\n';

const claudeEdit = (file, extra = {}) => ({
  session_id: 's1', cwd: WS, hook_event_name: 'PostToolUse', tool_name: 'Edit',
  tool_input: { file_path: `${WS}/${file}` }, ...extra,
});
const stop = (extra = {}) => ({ session_id: 's1', cwd: WS, hook_event_name: 'Stop', stop_hook_active: false, ...extra });

export default [
  {
    id: 'hook-stop-baseline-new-finding', workspace: 'hook-project', files: CACHE_FILES,
    normalize: [['("stopBaseline":\\{"version":1,"engine":")[^"]+', 'g', '$1<ENGINE_VERSION>']],
    setup(ws) {
      fs.writeFileSync(`${ws}/src/routes/new.ts`, IMMEDIATE_SQL_TS);
    },
    steps: [
      { verb: 'hook', stdin: claudeEdit('src/routes/new.ts', {
        tool_name: 'Write',
        tool_response: {
          type: 'create', filePath: `${WS}/src/routes/new.ts`, originalFile: null,
          content: IMMEDIATE_SQL_TS,
        },
      }) },
      { verb: 'hook', stdin: stop() },
    ],
  },
  {
    id: 'hook-stop-baseline-import-only', workspace: 'hook-project', files: CACHE_FILES,
    normalize: [['("stopBaseline":\\{"version":1,"engine":")[^"]+', 'g', '$1<ENGINE_VERSION>']],
    setup(ws) {
      fs.writeFileSync(`${ws}/src/report.ts`, DEEP_LOG_TS);
    },
    steps: [
      { verb: 'hook', stdin: claudeEdit('src/report.ts', {
        tool_response: {
          filePath: `${WS}/src/report.ts`,
          originalFile: `import dead from 'dead';\n${DEEP_LOG_TS}`,
          oldString: "import dead from 'dead';\n", newString: '', replaceAll: false, userModified: false,
        },
      }) },
      { verb: 'hook', stdin: stop() },
    ],
  },
  // Stop reports only files THIS session edited (never other sessions'
  // writes in a shared checkout), skips UI files and plain scripts without
  // backend docs, and emits stale-sidecar notice once.
  {
    id: 'hook-stop-session-only-no-discovery', workspace: 'hook-project', files: CACHE_FILES,
    setup(ws) {
      fs.mkdirSync(`${ws}/src/pipeline`, { recursive: true });
      fs.writeFileSync(`${ws}/src/other.ts`, IMMEDIATE_SQL_TS);
      fs.writeFileSync(`${ws}/src/pipeline/worker.ts`, DEEP_LOG_TS);
      fs.writeFileSync(`${ws}/src/mine.ts`, IMMEDIATE_SQL_TS);
    },
    steps: [
      { verb: 'hook', stdin: stop({ session_id: '019a0000-0000-7000-8000-000000000001' }) },
      { verb: 'hook', stdin: claudeEdit('src/mine.ts', { session_id: '019a0000-0000-7000-8000-000000000001' }) },
      { verb: 'hook', stdin: stop({ session_id: '019a0000-0000-7000-8000-000000000001' }) },
      { verb: 'hook', stdin: stop({ session_id: '019a0000-0000-7000-8000-000000000001' }) },
    ],
  },
  {
    id: 'hook-backend-scope-skips-ui-and-gates-scripts', workspace: 'hook-project', files: CACHE_FILES,
    setup(ws) {
      fs.rmSync(`${ws}/SYSTEM.md`, { force: true });
      fs.mkdirSync(`${ws}/.platypus`, { recursive: true });
      fs.writeFileSync(`${ws}/ARCHITECTURE.md`, '---\ntopology: monolith\n---\n');
      fs.writeFileSync(`${ws}/.platypus/architecture.json`, '{}\n');
      fs.utimesSync(`${ws}/.platypus/architecture.json`, 1600000000, 1600000000);
    },
    steps: [
      { verb: 'hook', stdin: claudeEdit('src/components/Card.tsx') },
      { verb: 'hook', stdin: claudeEdit('src/routes/orders.ts') },
      { verb: 'hook', stdin: claudeEdit('db/schema.sql') },
      { verb: 'hook', stdin: claudeEdit('.env.example') },
      {
        verb: 'hook',
        setup(ws) {
          fs.rmSync(`${ws}/ARCHITECTURE.md`, { force: true });
          fs.rmSync(`${ws}/.platypus/architecture.json`, { force: true });
        },
        stdin: claudeEdit('src/routes/orders.ts'),
      },
    ],
  },
  // --- hook: per-edit ---
  { id: 'hook-edit-orders-ts', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('src/routes/orders.ts'), files: CACHE_FILES },
  { id: 'hook-edit-clean-sql', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('db/schema.sql'), files: CACHE_FILES },
  { id: 'hook-edit-clean-ts', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('src/util.ts'), files: CACHE_FILES },
  { id: 'hook-edit-tsx-skips', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('src/components/Card.tsx'), files: CACHE_FILES },
  { id: 'hook-edit-css-skips', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('src/components/Card.module.css'), files: CACHE_FILES },
  { id: 'hook-edit-html-skips', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('src/page.html'), files: CACHE_FILES },
  { id: 'hook-edit-missing-file', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('src/routes/nope.ts'), files: CACHE_FILES },
  { id: 'hook-edit-outside-project', verb: 'hook', workspace: 'hook-project', stdin: { ...claudeEdit('x'), tool_input: { file_path: '<REPO>/crates/hook/tests/fixtures/unused-outside.ts' } }, files: CACHE_FILES },
  { id: 'hook-edit-sensitive', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('.env.local'), files: CACHE_FILES },
  { id: 'hook-edit-generated', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('dist/bundle.ts'), files: CACHE_FILES },
  { id: 'hook-edit-write-tool', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('src/routes/orders.ts', { tool_name: 'Write' }), files: CACHE_FILES },
  { id: 'hook-edit-multiedit', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('src/routes/orders.ts', { tool_name: 'MultiEdit' }), files: CACHE_FILES },
  { id: 'hook-edit-no-file-path', verb: 'hook', workspace: 'hook-project', stdin: { session_id: 's1', cwd: WS, hook_event_name: 'PostToolUse', tool_name: 'Edit', tool_input: {} }, files: CACHE_FILES },
  { id: 'hook-stdin-empty', verb: 'hook', workspace: 'hook-project', stdin: '', files: CACHE_FILES },
  { id: 'hook-stdin-malformed', verb: 'hook', workspace: 'hook-project', stdin: '{not json', files: CACHE_FILES },
  { id: 'hook-stdin-array', verb: 'hook', workspace: 'hook-project', stdin: '[1,2]', files: CACHE_FILES },
  { id: 'hook-env-disabled', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('src/routes/orders.ts'), env: { PLATYPUS_HOOK_DISABLED: '1' }, files: CACHE_FILES },
  { id: 'hook-env-reentrant', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('src/routes/orders.ts'), env: { PLATYPUS_HOOK_DEPTH: '1' }, files: CACHE_FILES },
  { id: 'hook-env-quiet', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('src/routes/orders.ts'), env: { PLATYPUS_HOOK_QUIET: '1' }, files: CACHE_FILES },
  { id: 'hook-harness-github-edit', verb: 'hook', workspace: 'hook-project', stdin: { sessionId: 'g1', cwd: WS, toolName: 'edit', toolArgs: JSON.stringify({ path: 'src/routes/orders.ts', old_str: 'a', new_str: 'b' }) }, files: CACHE_FILES },
  { id: 'hook-harness-github-apply-patch', verb: 'hook', workspace: 'hook-project', stdin: { sessionId: 'g1', cwd: WS, toolName: 'apply_patch', toolArgs: '*** Begin Patch\n*** Update File: src/routes/orders.ts\n@@\n-x\n+y\n*** End Patch' }, files: CACHE_FILES },
  { id: 'hook-harness-codex-apply-patch', verb: 'hook', workspace: 'hook-project', stdin: { session_id: 'c1', cwd: WS, hook_event_name: 'PostToolUse', tool_name: 'apply_patch', tool_input: { command: '*** Begin Patch\n*** Update File: src/routes/orders.ts\n@@\n-x\n+y\n*** End Patch' } }, files: CACHE_FILES },
  { id: 'hook-harness-cursor-shaped', verb: 'hook', workspace: 'hook-project', stdin: { conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'Write', tool_input: { path: 'src/routes/orders.ts' } }, files: CACHE_FILES },
  {
    id: 'hook-harness-cursor-post-tool-use', verb: 'hook', workspace: 'hook-project', files: CACHE_FILES,
    stdin: {
      conversation_id: 'cv1', generation_id: 'g1', session_id: 'cv1', hook_event_name: 'postToolUse',
      cursor_version: '3.21.18', workspace_roots: [WS], user_email: null, transcript_path: null, model: 'composer-2',
      tool_name: 'Write', tool_input: { file_path: `${WS}/src/routes/orders.ts`, content: '' },
      tool_output: '{}', duration: 12, tool_use_id: 't1',
    },
  },
  // Two Platypus hooks for one edit: the second invocation finds the claim
  // and stays silent; the next tool call scans again.
  {
    id: 'hook-duplicate-event-scans-once', workspace: 'hook-project', files: CACHE_FILES,
    steps: [
      { verb: 'hook', stdin: claudeEdit('src/routes/orders.ts', { tool_use_id: 'toolu_dup' }), env: { PLATYPUS_HOOK_HARNESS: 'claude' } },
      { verb: 'hook', stdin: claudeEdit('src/routes/orders.ts', { tool_use_id: 'toolu_dup' }) },
      { verb: 'hook', stdin: claudeEdit('src/util.ts', { tool_use_id: 'toolu_next' }) },
    ],
  },
  { id: 'hook-harness-vscode-patch-string', verb: 'hook', workspace: 'hook-project', env: { PLATYPUS_HOOK_HARNESS: 'vscode' }, stdin: { session_id: 'v1', cwd: WS, hook_event_name: 'PostToolUse', tool_name: 'Edit', tool_input: '*** Begin Patch\n*** Update File: src/routes/orders.ts\n@@\n-a\n+b\n*** End Patch\n' } },
  { id: 'hook-harness-forced-github', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('src/routes/orders.ts'), env: { PLATYPUS_HOOK_HARNESS: 'github' }, files: CACHE_FILES },
  { id: 'hook-audit-log', verb: 'hook', workspace: 'hook-project', stdin: claudeEdit('src/routes/orders.ts'), env: { PLATYPUS_HOOK_LOG: `${WS}/.platypus/audit.ndjson` }, files: CACHE_FILES },
  {
    id: 'hook-config-disabled', verb: 'hook', workspace: 'hook-project',
    setup: (ws) => { fs.mkdirSync(`${ws}/.platypus`, { recursive: true }); fs.writeFileSync(`${ws}/.platypus/config.json`, JSON.stringify({ hook: { enabled: false } }, null, 2) + '\n'); },
    stdin: claudeEdit('src/routes/orders.ts'), files: CACHE_FILES,
  },
  {
    id: 'hook-config-ignore-rule', verb: 'hook', workspace: 'hook-project',
    setup: (ws) => { fs.mkdirSync(`${ws}/.platypus`, { recursive: true }); fs.writeFileSync(`${ws}/.platypus/config.json`, JSON.stringify({ detector: { ignoreRules: ['raw-sql-interpolation'] } }, null, 2) + '\n'); },
    stdin: claudeEdit('src/routes/orders.ts'), files: CACHE_FILES,
  },
  {
    id: 'hook-config-ignore-file', verb: 'hook', workspace: 'hook-project',
    setup: (ws) => { fs.mkdirSync(`${ws}/.platypus`, { recursive: true }); fs.writeFileSync(`${ws}/.platypus/config.json`, JSON.stringify({ detector: { ignoreFiles: ['src/routes/**'] } }, null, 2) + '\n'); },
    stdin: claudeEdit('src/routes/orders.ts'), files: CACHE_FILES,
  },
  {
    id: 'hook-config-per-edit-all', verb: 'hook', workspace: 'hook-project',
    setup: (ws) => { fs.mkdirSync(`${ws}/.platypus`, { recursive: true }); fs.writeFileSync(`${ws}/.platypus/config.json`, JSON.stringify({ hook: { perEditRules: 'all' } }, null, 2) + '\n'); },
    stdin: claudeEdit('src/routes/orders.ts'), files: CACHE_FILES,
  },
  {
    id: 'hook-config-max-findings-1', verb: 'hook', workspace: 'hook-project',
    setup: (ws) => { fs.mkdirSync(`${ws}/.platypus`, { recursive: true }); fs.writeFileSync(`${ws}/.platypus/config.json`, JSON.stringify({ hook: { perEditRules: 'all', limits: { maxFindings: 1, maxChars: 8000 } } }, null, 2) + '\n'); },
    stdin: claudeEdit('src/routes/orders.ts'), files: CACHE_FILES,
  },
  // Session flows
  {
    id: 'hook-session-fresh-then-pending-then-stop', verb: 'hook', workspace: 'hook-project', files: CACHE_FILES,
    steps: [
      { stdin: claudeEdit('src/routes/orders.ts') },
      { stdin: claudeEdit('src/routes/orders.ts') },
      { stdin: claudeEdit('db/schema.sql') },
      { stdin: claudeEdit('db/schema.sql') },
      { stdin: stop() },
      { stdin: stop() },
    ],
  },
  {
    id: 'hook-session-stop-active', verb: 'hook', workspace: 'hook-project', files: CACHE_FILES,
    steps: [{ stdin: claudeEdit('src/routes/orders.ts') }, { stdin: stop({ stop_hook_active: true }) }],
  },
  { id: 'hook-stop-no-touched', verb: 'hook', workspace: 'hook-project', stdin: stop(), files: CACHE_FILES },
  {
    id: 'hook-session-suppression-after-6', verb: 'hook', workspace: 'hook-project', files: CACHE_FILES,
    steps: Array.from({ length: 9 }, () => ({ stdin: claudeEdit('src/routes/orders.ts') })),
  },
  {
    id: 'hook-session-two-sessions', verb: 'hook', workspace: 'hook-project', files: CACHE_FILES,
    steps: [
      { stdin: claudeEdit('src/routes/orders.ts') },
      { stdin: claudeEdit('src/routes/orders.ts', { session_id: 's2' }) },
      { stdin: stop({ session_id: 's2' }) },
    ],
  },
  {
    id: 'hook-session-grok-edit-then-stop', verb: 'hook', workspace: 'hook-project', files: CACHE_FILES,
    steps: [
      { stdin: { sessionId: 'g1', cwd: WS, hookEventName: 'post_tool_use', toolName: 'str_replace', toolInput: { file_path: `${WS}/src/routes/orders.ts` } } },
      { stdin: { sessionId: 'g1', cwd: WS, hookEventName: 'stop', reason: 'end_turn' } },
      { stdin: { sessionId: 'g1', cwd: WS, hookEventName: 'stop', reason: 'shutdown' } },
      { stdin: { sessionId: 'g1', cwd: WS, hookEventName: 'stop', reason: 'end_turn', stopHookActive: true } },
    ],
  },
  {
    id: 'hook-session-codex-stop-decision', verb: 'hook', workspace: 'hook-project', files: CACHE_FILES,
    steps: [
      { stdin: claudeEdit('src/routes/orders.ts', { session_id: 'cx1', turn_id: 't-1' }) },
      { stdin: stop({ session_id: 'cx1', turn_id: 't-1' }) },
    ],
  },
  {
    id: 'hook-session-hermes-stop-decision', verb: 'hook', workspace: 'hook-project', files: CACHE_FILES,
    env: { PLATYPUS_HOOK_HARNESS: 'hermes' },
    steps: [
      { stdin: claudeEdit('src/routes/orders.ts', { session_id: 'hm1' }) },
      { stdin: stop({ session_id: 'hm1' }) },
    ],
  },
  {
    id: 'hook-stop-umbrella-cwd', verb: 'hook', workspace: 'hook-umbrella',
    files: ['.platypus/**', 'site/.platypus/**', 'app/.platypus/**'],
    steps: [
      { stdin: claudeEdit('site/src/a.ts', { session_id: 'u1' }) },
      { stdin: claudeEdit('app/src/b.ts', { session_id: 'u1' }) },
      { stdin: stop({ session_id: 'u1' }) },
      { stdin: stop({ session_id: 'u1' }) },
    ],
  },

  // --- hook-before-edit (Cursor) ---
  { id: 'hbe-write-with-findings', verb: 'hook-before-edit', workspace: 'hook-project', stdin: { hook_event_name: 'preToolUse', conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'Write', tool_input: { path: 'src/routes/new.ts', content: IMMEDIATE_SQL_TS } }, files: CACHE_FILES },
  { id: 'hbe-write-clean', verb: 'hook-before-edit', workspace: 'hook-project', stdin: { hook_event_name: 'preToolUse', conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'Write', tool_input: { path: 'src/routes/new.ts', content: 'export const ok = true;\n' } }, files: CACHE_FILES },
  { id: 'hbe-write-empty-content', verb: 'hook-before-edit', workspace: 'hook-project', stdin: { hook_event_name: 'preToolUse', conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'Write', tool_input: { path: 'src/routes/new.ts', content: '' } }, files: CACHE_FILES },
  { id: 'hbe-write-non-backend', verb: 'hook-before-edit', workspace: 'hook-project', stdin: { hook_event_name: 'preToolUse', conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'Write', tool_input: { path: 'src/data.json', content: '{}' } }, files: CACHE_FILES },
  { id: 'hbe-edit-projection', verb: 'hook-before-edit', workspace: 'hook-project', stdin: { hook_event_name: 'preToolUse', conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'StrReplace', tool_input: { path: 'src/routes/orders.ts', old_string: 'WHERE id =', new_string: 'WHERE order_id =' } }, files: CACHE_FILES },
  { id: 'hbe-edit-fragment-only', verb: 'hook-before-edit', workspace: 'hook-project', stdin: { hook_event_name: 'preToolUse', conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'Edit', tool_input: { path: 'src/util.ts', new_string: 'x' } }, files: CACHE_FILES },
  { id: 'hbe-edit-old-missing', verb: 'hook-before-edit', workspace: 'hook-project', stdin: { hook_event_name: 'preToolUse', conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'Edit', tool_input: { path: 'src/util.ts', old_string: 'NOPE', new_string: 'x' } }, files: CACHE_FILES },
  { id: 'hbe-shell-heredoc', verb: 'hook-before-edit', workspace: 'hook-project', stdin: { hook_event_name: 'preToolUse', conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'Shell', tool_input: { command: `cat > src/x.ts <<'EOF'\n${IMMEDIATE_SQL_TS}EOF\n` } }, files: CACHE_FILES },
  { id: 'hbe-shell-redirect-no-content', verb: 'hook-before-edit', workspace: 'hook-project', stdin: { hook_event_name: 'preToolUse', conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'Shell', tool_input: { command: 'echo hi > src/x.ts' } }, files: CACHE_FILES },
  { id: 'hbe-shell-cp', verb: 'hook-before-edit', workspace: 'hook-project', stdin: { hook_event_name: 'preToolUse', conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'Shell', tool_input: { command: 'cp src/routes/orders.ts src/copy.ts' } }, files: CACHE_FILES },
  { id: 'hbe-no-file', verb: 'hook-before-edit', workspace: 'hook-project', stdin: { hook_event_name: 'preToolUse', conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'Shell', tool_input: { command: 'ls' } }, files: CACHE_FILES },
  { id: 'hbe-stdin-empty', verb: 'hook-before-edit', workspace: 'hook-project', stdin: '', files: CACHE_FILES },
  { id: 'hbe-stdin-malformed', verb: 'hook-before-edit', workspace: 'hook-project', stdin: '{', files: CACHE_FILES },
  { id: 'hbe-env-disabled', verb: 'hook-before-edit', workspace: 'hook-project', stdin: '{', env: { PLATYPUS_HOOK_DISABLED: 'true' }, files: CACHE_FILES },
  { id: 'hbe-outside-project', verb: 'hook-before-edit', workspace: 'hook-project', stdin: { hook_event_name: 'preToolUse', conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'Write', tool_input: { path: '<REPO>/tests/x.ts', content: 'export const x = 1;\n' } }, files: CACHE_FILES },
  {
    id: 'hbe-denial-downgrade-after-6', verb: 'hook-before-edit', workspace: 'hook-project', files: CACHE_FILES,
    steps: Array.from({ length: 8 }, () => ({ stdin: { hook_event_name: 'preToolUse', conversation_id: 'cv1', workspace_roots: [WS], tool_name: 'Write', tool_input: { path: 'src/routes/new.ts', content: IMMEDIATE_SQL_TS } } })),
  },

  // --- hook-admin ---
  { id: 'hadmin-status-default', verb: 'hook-admin', workspace: 'hook-project', args: ['status'], files: CACHE_FILES },
  { id: 'hadmin-status-noargs', verb: 'hook-admin', workspace: 'hook-project', args: [], files: CACHE_FILES },
  { id: 'hadmin-unknown-action', verb: 'hook-admin', workspace: 'hook-project', args: ['bogus'], files: CACHE_FILES },
  { id: 'hadmin-off', verb: 'hook-admin', workspace: 'hook-project', args: ['off'], files: CACHE_FILES },
  {
    id: 'hadmin-user-account-install', verb: 'hook-admin', workspace: 'hook-project', platforms: ['linux', 'darwin'],
    env: { CLAUDE_CONFIG_DIR: '<WS>/claude-account' },
    files: [...CACHE_FILES, 'claude-account/installed-settings.json'],
    setup(ws) {
      for (const provider of ['.claude', '.cursor']) {
        fs.rmSync(`${ws}/${provider}/skills/platypus`, { recursive: true, force: true });
      }
      fs.mkdirSync(`${ws}/claude-account/skills/platypus/scripts`, { recursive: true });
      fs.writeFileSync(`${ws}/claude-account/skills/platypus/scripts/platypus`, '#!/bin/sh\n');
    },
    steps: [
      { args: ['on'] },
      { args: ['status'] },
      { args: ['on'], setup(ws) {
        fs.copyFileSync(`${ws}/claude-account/settings.json`, `${ws}/claude-account/installed-settings.json`);
        fs.rmSync(`${ws}/claude-account/skills/platypus`, { recursive: true, force: true });
        fs.rmSync(`${ws}/claude-account/settings.json`);
      } },
    ],
  },
  { id: 'hadmin-on', verb: 'hook-admin', workspace: 'hook-project', args: ['on'], files: CACHE_FILES },
  { id: 'hadmin-on-twice', verb: 'hook-admin', workspace: 'hook-project', files: CACHE_FILES, steps: [{ args: ['on'] }, { args: ['on'] }, { args: ['status'] }] },
  { id: 'hadmin-off-then-status', verb: 'hook-admin', workspace: 'hook-project', files: CACHE_FILES, steps: [{ args: ['off'] }, { args: ['status'] }, { args: ['on'] }, { args: ['status'] }] },
  {
    id: 'hadmin-on-coexists-with-impeccable', verb: 'hook-admin', workspace: 'hook-project', files: CACHE_FILES,
    setup: (ws) => {
      fs.mkdirSync(`${ws}/.claude`, { recursive: true });
      fs.writeFileSync(`${ws}/.claude/settings.local.json`, JSON.stringify({
        hooks: {
          PostToolUse: [{ matcher: 'Edit|Write', hooks: [{ type: 'command', command: '".claude/skills/impeccable/scripts/impeccable" hook' }] }],
          Stop: [{ hooks: [{ type: 'command', command: '".claude/skills/impeccable/scripts/impeccable" hook' }] }],
        },
      }, null, 2) + '\n');
      fs.mkdirSync(`${ws}/.cursor`, { recursive: true });
      fs.writeFileSync(`${ws}/.cursor/hooks.json`, JSON.stringify({
        version: 1,
        hooks: { postToolUse: [{ matcher: '^Write$', command: '".cursor/skills/impeccable/scripts/impeccable" hook' }] },
      }, null, 2) + '\n');
      fs.mkdirSync(`${ws}/.codex/skills/platypus/scripts`, { recursive: true });
      fs.writeFileSync(`${ws}/.codex/skills/platypus/scripts/platypus`, '#!/bin/sh\n');
      fs.writeFileSync(`${ws}/.codex/hooks.json`, JSON.stringify({
        hooks: { PostToolUse: [{ matcher: 'Edit|Write|apply_patch', hooks: [{ type: 'command', command: '".codex/skills/impeccable/scripts/impeccable" hook' }] }] },
      }, null, 2) + '\n');
    },
    args: ['on'],
  },
  { id: 'hadmin-ignore-rule', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-rule', 'Raw-Sql-Interpolation', '--reason', 'because', 'reasons'], files: CACHE_FILES },
  { id: 'hadmin-ignore-rule-missing', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-rule'], files: CACHE_FILES },
  { id: 'hadmin-ignore-rule-console-log', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-rule', 'unstructured-console-log'], files: CACHE_FILES },
  { id: 'hadmin-ignore-rule-console-log-all', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-rule', 'unstructured-console-log', '--all-values'], files: CACHE_FILES },
  { id: 'hadmin-ignore-rule-unknown-flag', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-rule', 'raw-sql-interpolation', '--nope'], files: CACHE_FILES },
  { id: 'hadmin-ignore-file', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-file', 'src/legacy/**'], files: CACHE_FILES },
  { id: 'hadmin-ignore-file-local', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-file', 'src/legacy/**', '--local'], files: CACHE_FILES },
  { id: 'hadmin-ignore-file-both-scopes', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-file', 'a/**', '--local', '--shared'], files: CACHE_FILES },
  { id: 'hadmin-ignore-file-reason', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-file', 'a/**', '--reason', 'x'], files: CACHE_FILES },
  { id: 'hadmin-ignore-file-two-globs', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-file', 'a/**', 'b/**'], files: CACHE_FILES },
  { id: 'hadmin-ignore-file-none', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-file'], files: CACHE_FILES },
  { id: 'hadmin-ignore-value-scoped', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-value', 'raw-sql-interpolation', '*', '--file', 'src/z.ts', '--files=src/a.ts', '--file', 'src/a.ts'], files: CACHE_FILES },
  { id: 'hadmin-ignore-value-wildcard-unscoped', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-value', 'raw-sql-interpolation', '*'], files: CACHE_FILES },
  { id: 'hadmin-ignore-value-file-missing-glob', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-value', 'raw-sql-interpolation', '*', '--file'], files: CACHE_FILES },
  { id: 'hadmin-ignore-value-file-empty', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-value', 'raw-sql-interpolation', '*', '--file='], files: CACHE_FILES },
  { id: 'hadmin-ignore-value-file-flag-as-glob', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-value', 'raw-sql-interpolation', '*', '--file', '--local'], files: CACHE_FILES },
  { id: 'hadmin-ignore-value-local', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-value', 'raw-sql-interpolation', '*', '--file', 'src/legacy/*.ts', '--local'], files: CACHE_FILES },
  { id: 'hadmin-ignore-value-missing', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-value', 'raw-sql-interpolation'], files: CACHE_FILES },
  { id: 'hadmin-ignore-value-unknown-flag', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-value', 'raw-sql-interpolation', '*', '--file', 'src/a.ts', '--wat'], files: CACHE_FILES },
  { id: 'hadmin-ignore-value-twice-updates-reason', verb: 'hook-admin', workspace: 'hook-project', files: CACHE_FILES, steps: [{ args: ['ignore-value', 'raw-sql-interpolation', '*', '--file', 'src/a.ts'] }, { args: ['ignore-value', 'raw-sql-interpolation', '*', '--file', 'src/a.ts', '--reason=second'] }, { args: ['status'] }] },
  { id: 'hadmin-ignore-value-inert-exact', verb: 'hook-admin', workspace: 'hook-project', args: ['ignore-value', 'raw-sql-interpolation', 'SELECT * FROM orders'], files: CACHE_FILES },
  { id: 'hadmin-ignore-value-inert-then-wildcard', verb: 'hook-admin', workspace: 'hook-project', files: CACHE_FILES, steps: [{ args: ['ignore-value', 'raw-sql-interpolation', 'SELECT * FROM orders'] }, { args: ['ignore-value', 'raw-sql-interpolation', '*', '--file', 'src/a.ts'] }, { args: ['status'] }] },
  { id: 'hadmin-reset-empty', verb: 'hook-admin', workspace: 'hook-project', args: ['reset'], files: CACHE_FILES },
  { id: 'hadmin-full-cycle', verb: 'hook-admin', workspace: 'hook-project', files: CACHE_FILES, steps: [{ args: ['ignore-rule', 'unstructured-console-log'] }, { args: ['ignore-file', 'x/**', '--local'] }, { args: ['ignore-value', 'raw-sql-interpolation', '*', '--file', 'src/a.ts'] }, { args: ['status'] }, { args: ['reset'] }, { args: ['status'] }] },
  {
    id: 'hadmin-legacy-migration', verb: 'hook-admin', workspace: 'hook-project', files: CACHE_FILES,
    setup: (ws) => { fs.mkdirSync(`${ws}/.platypus`, { recursive: true }); fs.writeFileSync(`${ws}/.platypus/config.json`, JSON.stringify({ hook: { enabled: true, quiet: true, ignoreRules: ['legacy-rule'], advisoryRules: 'include', consent: 'accepted' }, other: { keep: 1 } }, null, 2) + '\n'); },
    steps: [{ args: ['status'] }, { args: ['ignore-rule', 'raw-sql-interpolation'] }, { args: ['status'] }],
  },
  {
    id: 'hadmin-malformed-config', verb: 'hook-admin', workspace: 'hook-project', files: CACHE_FILES,
    setup: (ws) => { fs.mkdirSync(`${ws}/.platypus`, { recursive: true }); fs.writeFileSync(`${ws}/.platypus/config.json`, '{ nope'); },
    steps: [{ args: ['status'] }, { args: ['off'] }],
  },
  {
    id: 'hadmin-on-repairs-existing-manifest', verb: 'hook-admin', workspace: 'hook-project', files: CACHE_FILES,
    setup: (ws) => { fs.mkdirSync(`${ws}/.claude`, { recursive: true }); fs.writeFileSync(`${ws}/.claude/settings.local.json`, JSON.stringify({ permissions: { allow: ['Bash(ls)'] }, hooks: { PostToolUse: [{ matcher: 'Edit', hooks: [{ type: 'command', command: '"old/skills/platypus/scripts/platypus" hook' }] }, { matcher: 'Write', hooks: [{ type: 'command', command: 'echo other' }] }] } }, null, 2) + '\n'); },
    args: ['on'],
  },
  {
    id: 'hadmin-on-migrates-cursor-gate', verb: 'hook-admin', workspace: 'hook-project', files: CACHE_FILES,
    setup: (ws) => { fs.mkdirSync(`${ws}/.cursor`, { recursive: true }); fs.writeFileSync(`${ws}/.cursor/hooks.json`, JSON.stringify({ version: 1, hooks: { preToolUse: [{ command: './audit.sh', matcher: 'Shell' }, { command: '[ ! -f ".cursor/skills/platypus/scripts/platypus" ] || ".cursor/skills/platypus/scripts/platypus" hook-before-edit', timeout: 5 }], stop: [{ command: './notify.sh' }] } }, null, 2) + '\n'); },
    args: ['on'],
  },
  {
    id: 'hadmin-on-malformed-manifest-backup', verb: 'hook-admin', workspace: 'hook-project', files: [...CACHE_FILES, '.cursor/hooks.json.bak'],
    setup: (ws) => { fs.mkdirSync(`${ws}/.cursor`, { recursive: true }); fs.writeFileSync(`${ws}/.cursor/hooks.json`, '{ broken'); },
    args: ['on'],
  },
];
