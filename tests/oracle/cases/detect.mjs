/**
 * `platypus detect` and `platypus ignores` corpus.
 *
 * Covers the backend CLI surface (`--help`, `--version`, `--list-rules`,
 * `--scope`, `--no-advisory`, `--github`, `--sarif`, `--changed`,
 * `--report-unused-ignores`, `--fix` stub), antipattern fixture sweeps under
 * `tests/fixtures/antipatterns/`, project config / `ARCHITECTURE.md` /
 * inline-ignore behavior (`detect-config` and `detect-extensions`),
 * Impeccable coexistence (`PRODUCT.md` / `DESIGN.md` / `.tsx` ignored), and
 * `platypus ignores`.
 */
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

/**
 * A full-stack coexistence project: Impeccable's `PRODUCT.md` + `DESIGN.md` +
 * frontend `.tsx` sit alongside Platypus's `SYSTEM.md` + `ARCHITECTURE.md` +
 * backend route handler. `platypus detect` scans only backend files.
 */
function stageCoexistenceProject(ws) {
  fs.writeFileSync(path.join(ws, 'package.json'), '{"name":"coexist-api"}\n');
  fs.writeFileSync(
    path.join(ws, 'PRODUCT.md'),
    '# Impeccable Product\n\n## Platform\n\nweb\n',
  );
  fs.writeFileSync(
    path.join(ws, 'DESIGN.md'),
    '---\ncolors:\n  primary: "#7c3aed"\n---\n# Brand\n',
  );
  fs.writeFileSync(
    path.join(ws, 'SYSTEM.md'),
    '# Coexist API\n\n<!-- platypus:system-schema 1 -->\n\n## Topology\n\nmodular-monolith\n',
  );
  fs.writeFileSync(
    path.join(ws, 'ARCHITECTURE.md'),
    '---\ntopology: modular-monolith\nlayers:\n  order: [domain, application, infrastructure, transport]\n---\n\n# Coexist API\n',
  );
  fs.mkdirSync(path.join(ws, 'src', 'components'), { recursive: true });
  fs.mkdirSync(path.join(ws, 'src', 'routes'), { recursive: true });
  fs.writeFileSync(
    path.join(ws, 'src', 'components', 'Hero.tsx'),
    'export const Hero = () => (\n'
      + '  <section className="bg-gradient-to-r from-violet-600 to-indigo-600">\n'
      + '    <h1 style={{ fontFamily: "Inter" }}>Orders</h1>\n'
      + '  </section>\n);\n',
  );
  fs.writeFileSync(
    path.join(ws, 'src', 'routes', 'orders.ts'),
    'import { Pool } from "pg";\nconst pool = new Pool();\n'
      + 'export function getOrder(id: string) {\n'
      + '  return pool.query(`SELECT id FROM orders WHERE id = \'${id}\'`);\n'
      + '}\n',
  );
}

// A git repo with one commit, then a backend change of every kind on top of it,
// for `detect --changed`. Git runs isolated from the user's config.
const GIT_ENV = {
  GIT_AUTHOR_NAME: 'Oracle', GIT_AUTHOR_EMAIL: 'oracle@example.com', GIT_AUTHOR_DATE: '2026-01-02T03:04:05Z',
  GIT_COMMITTER_NAME: 'Oracle', GIT_COMMITTER_EMAIL: 'oracle@example.com', GIT_COMMITTER_DATE: '2026-01-02T03:04:05Z',
  GIT_CONFIG_NOSYSTEM: '1', GIT_CONFIG_GLOBAL: '/dev/null',
};
const git = (ws, ...args) => execFileSync('git', ['-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null', '-c', 'core.fsmonitor=false', '-c', 'init.defaultBranch=main', ...args], { cwd: ws, env: { ...process.env, ...GIT_ENV }, stdio: 'ignore' });
const FLAGGED_TS = 'export function run(fn: () => void) {\n  try {\n    fn();\n  } catch {}\n}\n';
function stageChangedRepo(ws, { dirty = true } = {}) {
  const put = (rel, text) => {
    fs.mkdirSync(path.dirname(path.join(ws, rel)), { recursive: true });
    fs.writeFileSync(path.join(ws, rel), text);
  };
  put('.gitignore', '.oracle-home/\nignored/\n');
  put('src/clean.ts', FLAGGED_TS);
  put('src/modified.ts', 'export const ok = true;\n');
  put('src/deleted.ts', FLAGGED_TS);
  git(ws, 'init', '-q');
  git(ws, 'add', '.');
  git(ws, 'commit', '-qm', 'init');
  if (!dirty) return;
  put('src/modified.ts', FLAGGED_TS);
  fs.rmSync(path.join(ws, 'src/deleted.ts'));
  put('src/client.py', 'import requests\n\ndef fetch_user():\n    return requests.get("https://api.example.com/user")\n');
  put('src/Hero.tsx', 'export const Hero = () => <div className="bg-purple-600">UI</div>;\n');
  put('src/notes.md', 'console.log("docs");\n');
  put('ignored/skip.ts', FLAGGED_TS);
}

const RAW_SQL_TS = 'import { Pool } from "pg";\nconst pool = new Pool();\nexport function q(id: string) { return pool.query(`SELECT id FROM orders WHERE id = \'${id}\'`); }\n';
const CLEAN_TS = 'export function add(a: number, b: number) { return a + b; }\n';

export default function cases() {
  const out = [];

  out.push(
    // Flag surface and errors
    { id: 'detect-help', verb: 'detect', args: ['--help'] },
    { id: 'detect-github-json', verb: 'detect', args: ['--github', '--json'] },
    { id: 'detect-github-list-rules', verb: 'detect', args: ['--list-rules', '--github'] },
    {
      id: 'detect-github', verb: 'detect',
      setup: (ws) => fs.writeFileSync(path.join(ws, 'orders.ts'), RAW_SQL_TS),
      args: ['--no-config', '--github', 'orders.ts'],
    },
    {
      id: 'detect-github-clean', verb: 'detect',
      setup: (ws) => fs.writeFileSync(path.join(ws, 'ok.ts'), CLEAN_TS),
      args: ['--no-config', '--github', 'ok.ts'],
    },
    {
      // Live file-level waiver, stale file-level waiver, partial multi-rule line
      // waiver, stale next-line, live next-line, and file-level `*` on a clean file.
      id: 'detect-unused-ignores', verb: 'detect',
      args: [
        '--no-architecture', '--json', '--report-unused-ignores',
        '<REPO>/crates/detect/tests/fixtures/unused-ignores/migration.sql',
        '<REPO>/crates/detect/tests/fixtures/unused-ignores/quiet.ts',
        '<REPO>/crates/detect/tests/fixtures/unused-ignores/service.ts',
      ],
      isolateHome: false,
    },
    // --changed: backend files git reports as changed.
    { id: 'detect-changed-json', verb: 'detect', setup: (ws) => stageChangedRepo(ws), args: ['--no-config', '--json', '--changed'] },
    { id: 'detect-changed-text', verb: 'detect', setup: (ws) => stageChangedRepo(ws), args: ['--no-config', '--changed'] },
    { id: 'detect-changed-clean', verb: 'detect', setup: (ws) => stageChangedRepo(ws, { dirty: false }), args: ['--no-config', '--changed'] },
    { id: 'detect-changed-clean-json', verb: 'detect', setup: (ws) => stageChangedRepo(ws, { dirty: false }), args: ['--no-config', '--json', '--changed'] },
    { id: 'detect-changed-not-a-repo', verb: 'detect', args: ['--json', '--changed'] },
    { id: 'detect-changed-with-target', verb: 'detect', setup: (ws) => stageChangedRepo(ws), args: ['--changed', 'src'] },
    { id: 'detect-sarif-json', verb: 'detect', args: ['--sarif', '--json'] },
    {
      id: 'detect-sarif', verb: 'detect',
      setup: (ws) => fs.writeFileSync(path.join(ws, 'orders.ts'), RAW_SQL_TS),
      args: ['--no-config', '--sarif', 'orders.ts'],
      // driver.version is the crate version. The lookahead keeps the SARIF
      // log version (2.1.0, which is followed by "runs") pinned.
      normalize: [[
        '"version": "\\d+\\.\\d+\\.\\d+"(?=,\\s+"informationUri")',
        '',
        '"version": "<ENGINE>"',
      ]],
    },
    {
      id: 'detect-sarif-clean', verb: 'detect',
      setup: (ws) => fs.writeFileSync(path.join(ws, 'ok.ts'), CLEAN_TS),
      args: ['--no-config', '--sarif', 'ok.ts'],
      normalize: [[
        '"version": "\\d+\\.\\d+\\.\\d+"(?=,\\s+"informationUri")',
        '',
        '"version": "<ENGINE>"',
      ]],
    },
    { id: 'detect-list-rules', verb: 'detect', args: ['--list-rules'] },
    { id: 'detect-list-rules-json', verb: 'detect', args: ['--list-rules', '--json'] },
    { id: 'detect-list-rules-quiet', verb: 'detect', args: ['--list-rules', '--quiet'] },
    { id: 'detect-list-rules-with-target', verb: 'detect', args: ['--list-rules', 'src/'] },
    { id: 'detect-no-args', verb: 'detect', args: [] },
    { id: 'detect-missing-file', verb: 'detect', args: ['--no-config', 'does-not-exist.ts'] },
    { id: 'detect-missing-file-json', verb: 'detect', args: ['--no-config', '--json', 'does-not-exist.ts'] },
    // A target that cannot be scanned forces exit 1, taking precedence over findings.
    {
      id: 'detect-missing-file-with-findings', verb: 'detect',
      setup: (ws) => fs.writeFileSync(path.join(ws, 'orders.ts'), RAW_SQL_TS),
      args: ['--no-config', '--json', 'orders.ts', 'does-not-exist.ts'],
    },
    // A clean target next to one that cannot be scanned prints no `[]`.
    {
      id: 'detect-missing-file-with-clean-json', verb: 'detect',
      setup: (ws) => fs.writeFileSync(path.join(ws, 'clean.ts'), CLEAN_TS),
      args: ['--no-config', '--json', 'clean.ts', 'does-not-exist.ts'],
    },
    {
      id: 'detect-unreadable-file-json', verb: 'detect', platforms: ['linux', 'darwin'],
      setup: (ws) => {
        const p = path.join(ws, 'locked.ts');
        fs.writeFileSync(p, RAW_SQL_TS);
        fs.chmodSync(p, 0o000);
      },
      args: ['--no-config', '--json', 'locked.ts'],
    },
    {
      id: 'detect-unreadable-file-in-dir', verb: 'detect', platforms: ['linux', 'darwin'],
      setup: (ws) => {
        fs.writeFileSync(path.join(ws, 'a.ts'), RAW_SQL_TS);
        const p = path.join(ws, 'b.ts');
        fs.writeFileSync(p, RAW_SQL_TS);
        fs.chmodSync(p, 0o000);
      },
      args: ['--no-config', '--json', '.'],
    },
    { id: 'detect-unknown-flag', verb: 'detect', args: ['--bogus', 'a.ts'], setup: (ws) => fs.writeFileSync(path.join(ws, 'a.ts'), RAW_SQL_TS) },
    { id: 'cli-help', verb: 'cli-help', args: [], env: { PLATYPUS_HOME: '<WS>/platypus-home' } },
    {
      id: 'cli-version', verb: 'cli-version', args: [],
      // A fixture skill dir keeps the golden off every release cadence.
      setup: (ws) => fs.writeFileSync(path.join(ws, 'SKILL.md'), '---\nname: platypus\nversion: 9.9.9\n---\n'),
      env: { PLATYPUS_SKILL_DIR: '<WS>' },
    },

    // Antipattern fixture sweeps (`tests/fixtures/antipatterns/`)
    { id: 'detect-dir-json-all-fixtures', verb: 'detect', args: ['--no-config', '--no-architecture', '--json', '<REPO>/tests/fixtures/antipatterns'], isolateHome: false },
    { id: 'detect-dir-text-all-fixtures', verb: 'detect', args: ['--no-config', '--no-architecture', '<REPO>/tests/fixtures/antipatterns'], isolateHome: false },
    { id: 'detect-dir-quiet-all-fixtures', verb: 'detect', args: ['--no-config', '--no-architecture', '--quiet', '<REPO>/tests/fixtures/antipatterns'], isolateHome: false },
    { id: 'detect-no-advisory-json', verb: 'detect', args: ['--no-config', '--no-architecture', '--no-advisory', '--json', '<REPO>/tests/fixtures/antipatterns'], isolateHome: false },
    { id: 'detect-no-advisory-text', verb: 'detect', args: ['--no-config', '--no-architecture', '--no-advisory', '<REPO>/tests/fixtures/antipatterns'], isolateHome: false },
    ...['security', 'resilience', 'data', 'api', 'observability'].map((scope) => ({
      id: `detect-scope-${scope}`,
      verb: 'detect',
      args: ['--no-config', '--no-architecture', '--scope', scope, '--json', `<REPO>/tests/fixtures/antipatterns`],
      isolateHome: false,
    })),
    {
      id: 'detect-scope-architecture', verb: 'detect', workspace: 'detect-config',
      args: ['--no-config', '--scope', 'architecture', '--json', 'src'],
    },

    // Project config, ARCHITECTURE.md, inline ignores (detect-config workspace)
    { id: 'detect-config-domain-json', verb: 'detect', workspace: 'detect-config', args: ['--json', 'src/domain/order.ts'] },
    { id: 'detect-config-domain-text', verb: 'detect', workspace: 'detect-config', args: ['src/domain/order.ts'] },
    { id: 'detect-config-domain-no-config', verb: 'detect', workspace: 'detect-config', args: ['--no-config', '--json', 'src/domain/order.ts'] },
    { id: 'detect-config-domain-no-architecture', verb: 'detect', workspace: 'detect-config', args: ['--no-architecture', '--json', 'src/domain/order.ts'] },
    { id: 'detect-config-dir-json', verb: 'detect', workspace: 'detect-config', args: ['--json', 'src'] },
    { id: 'detect-config-dir-text', verb: 'detect', workspace: 'detect-config', args: ['src'] },
    { id: 'detect-config-dir-dot', verb: 'detect', workspace: 'detect-config', args: ['--json', '.'] },
    { id: 'detect-config-inline-json', verb: 'detect', workspace: 'detect-config', args: ['--json', 'src/inline.ts'] },
    { id: 'detect-config-inline-disabled', verb: 'detect', workspace: 'detect-config', args: ['--no-inline-ignores', '--json', 'src/inline.ts'] },
    { id: 'detect-config-sql-json', verb: 'detect', workspace: 'detect-config', args: ['--json', 'src/db/query.sql'] },
    { id: 'detect-config-sql-text', verb: 'detect', workspace: 'detect-config', args: ['src/db/query.sql'] },
    { id: 'detect-config-vendor-ignored', verb: 'detect', workspace: 'detect-config', args: ['--json', 'src/vendor/ignored.ts'] },
    { id: 'detect-config-from-subdir', verb: 'detect', workspace: 'detect-config', cwd: 'src', args: ['--json', 'domain/order.ts'] },

    // detector.extensions in directory walks
    { id: 'detect-config-extensions-dir-json', verb: 'detect', workspace: 'detect-extensions', args: ['--json', '--no-architecture', 'db/queries'] },
    { id: 'detect-config-extensions-file-json', verb: 'detect', workspace: 'detect-extensions', args: ['--json', '--no-architecture', 'db/queries/orders.psql'] },
    { id: 'detect-config-extensions-dir-no-config', verb: 'detect', workspace: 'detect-extensions', args: ['--no-config', '--json', 'db/queries'] },
    { id: 'detect-config-extensions-dir-text', verb: 'detect', workspace: 'detect-extensions', args: ['--no-architecture', 'db/queries'] },
    { id: 'detect-config-extensions-file-text-no-config', verb: 'detect', workspace: 'detect-extensions', args: ['--no-config', '--no-architecture', 'db/queries/orders.psql'] },

    // A file in one project must not pick up another project's ARCHITECTURE.md or config
    {
      id: 'detect-config-cross-project', verb: 'detect', workspace: 'detect-config',
      setup: (ws) => fs.writeFileSync(path.join(ws, '..', 'other.ts'), 'export function log() { console.log("other"); }\n'),
      args: ['--json', '../other.ts'],
    },

    // `**/` must match root and nested paths without swallowing adjacent names.
    {
      id: 'detect-ignore-globstar-directory-boundary-json', verb: 'detect',
      setup: (ws) => {
        fs.writeFileSync(path.join(ws, 'package.json'), '{"name":"globstar-ignore"}\n');
        fs.mkdirSync(path.join(ws, 'docs'), { recursive: true });
        fs.mkdirSync(path.join(ws, '.platypus'));
        fs.writeFileSync(
          path.join(ws, '.platypus', 'config.json'),
          JSON.stringify({ detector: { ignoreFiles: ['**/index.ts'] } }) + '\n',
        );
        for (const file of ['index.ts', 'docs/index.ts', 'safeindex.ts', 'docs/safeindex.ts']) {
          fs.writeFileSync(path.join(ws, file), RAW_SQL_TS);
        }
      },
      args: ['--json', '.'],
    },

    // Coexistence: Impeccable docs and frontend files stay untouched while backend findings report.
    {
      id: 'detect-coexistence', verb: 'detect',
      setup: (ws) => stageCoexistenceProject(ws),
      args: ['--json', '.'],
    },

    {
      id: 'detect-fix-stub', verb: 'detect',
      args: ['--fix', '.'],
    },

    // `platypus ignores`
    { id: 'ignores-list-empty', verb: 'ignores', workspace: 'ctx-empty', args: ['list'] },
    { id: 'ignores-list-populated', verb: 'ignores', workspace: 'detect-config', args: ['list'] },
  );

  return out;
}
