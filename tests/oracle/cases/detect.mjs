/**
 * `impeccable detect` corpus.
 *
 * Every antipattern fixture is scanned individually in JSON and text mode with
 * --no-config (the repo's own .impeccable config ignores tests/fixtures), plus
 * directory scans, project-config / DESIGN.md / inline-ignore behaviour from
 * the detect-config workspace, and the flag surface (help, scope, quiet,
 * no-advisory, errors).
 */
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

/**
 * A project whose DESIGN.md declares `primary` and whose pages wear purple:
 * a static HTML page with a purple heading and a violet gradient, and a
 * component with Tailwind purple classes.
 */
function stageBrandProject(ws, primary) {
  fs.writeFileSync(path.join(ws, 'package.json'), '{"name":"brand"}\n');
  fs.writeFileSync(
    path.join(ws, 'DESIGN.md'),
    `---\ncolors:\n  primary: "${primary}"\n  surface: "#ffffff"\n---\n# Brand\n\nThe primary colour is the brand.\n`,
  );
  fs.mkdirSync(path.join(ws, 'src'), { recursive: true });
  fs.writeFileSync(
    path.join(ws, 'src', 'page.html'),
    '<!doctype html>\n<html lang="en">\n<head>\n<style>\n'
      + 'h1 { color: #5c2d91; font-size: 32px; }\n'
      + '.promo { color: #7c3aed; }\n'
      + '</style>\n</head>\n<body>\n<h1>Featured services</h1>\n'
      + '<p class="promo">The brand purple on a promotion.</p>\n</body>\n</html>\n',
  );
  fs.writeFileSync(
    path.join(ws, 'src', 'Hero.jsx'),
    'export const Hero = () => (\n'
      + '  <section className="bg-gradient-to-r from-violet-600 to-indigo-600">\n'
      + '    <h1 className="text-purple-700 text-5xl">Featured services</h1>\n'
      + '  </section>\n);\n',
  );
}

// A git repo with one commit, then a change of every kind on top of it, for
// `detect --changed`. Git runs isolated from the user's config.
const GIT_ENV = {
  GIT_AUTHOR_NAME: 'Oracle', GIT_AUTHOR_EMAIL: 'oracle@example.com', GIT_AUTHOR_DATE: '2026-01-02T03:04:05Z',
  GIT_COMMITTER_NAME: 'Oracle', GIT_COMMITTER_EMAIL: 'oracle@example.com', GIT_COMMITTER_DATE: '2026-01-02T03:04:05Z',
  GIT_CONFIG_NOSYSTEM: '1', GIT_CONFIG_GLOBAL: '/dev/null',
};
const git = (ws, ...args) => execFileSync('git', ['-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null', '-c', 'core.fsmonitor=false', '-c', 'init.defaultBranch=main', ...args], { cwd: ws, env: { ...process.env, ...GIT_ENV }, stdio: 'ignore' });
const FLAGGED_CSS = '.a { font-family: Inter, sans-serif; }\n';
function stageChangedRepo(ws, { dirty = true } = {}) {
  const put = (rel, text) => {
    fs.mkdirSync(path.dirname(path.join(ws, rel)), { recursive: true });
    fs.writeFileSync(path.join(ws, rel), text);
  };
  put('.gitignore', '.oracle-home/\nignored/\n');
  put('src/clean.css', FLAGGED_CSS);
  put('src/modified.css', '.m { color: red; }\n');
  put('src/deleted.css', FLAGGED_CSS);
  git(ws, 'init', '-q');
  git(ws, 'add', '.');
  git(ws, 'commit', '-qm', 'init');
  if (!dirty) return;
  put('src/modified.css', FLAGGED_CSS);
  fs.rmSync(path.join(ws, 'src/deleted.css'));
  put('src/New.jsx', 'export const New = () => <p style={{ fontFamily: "Inter" }}>new</p>;\n');
  put('src/notes.md', 'font-family: Inter\n');
  put('ignored/skip.css', FLAGGED_CSS);
}

export default function cases() {
  const out = [];

  out.push(
    {
      id: 'detect-jsx-commented-img', verb: 'detect',
      setup: (ws) => fs.writeFileSync(path.join(ws, 'repro.tsx'), `function Row({ label, value }: { label: string; value: string }) {
  return (
    <>
      <dt>{label}</dt>
      <dd>{value}</dd>
    </>
  );
}

function Thumb({ url }: { url?: string }) {
  return (
    <div>
      {url ? (
        // Plain <img>: presigned thumbnail URL
        <img src={url} alt="" />
      ) : null}
    </div>
  );
}
`),
      args: ['--no-config', '--json', 'repro.tsx'],
    },
    // REN-2849: diagonal ambient drift (vertical travel >= half horizontal) is
    // not a horizontal marquee, while a true horizontal loop still fires.
    {
      id: 'detect-marquee-diagonal-drift', verb: 'detect',
      setup: (ws) => fs.writeFileSync(path.join(ws, 'city-painting.html'), `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<style>
  body { margin: 0; padding: 24px; background: #fff; color: #1a1a1a; font: 16px/1.5 system-ui, sans-serif; }
  .cp__flock { animation: cp-fly 28s linear infinite; }
  .ticker { animation: ticker-scroll 18s linear infinite; }
  @keyframes cp-fly { from { transform: translate(28%, 72%); } to { transform: translate(108%, -8%); } }
  @keyframes ticker-scroll { from { transform: translate(0%, -50%); } to { transform: translate(-50%, -50%); } }
</style>
</head>
<body>
  <div class="cp__flock"><i></i></div>
  <div class="ticker"><span>Breaking news</span></div>
</body>
</html>
`),
      args: ['--no-config', '--json', 'city-painting.html'],
    },
    // Flag surface and errors
    { id: 'detect-help', verb: 'detect', args: ['--help'] },
    { id: 'detect-github-json', verb: 'detect', args: ['--github', '--json'] },
    { id: 'detect-github-list-rules', verb: 'detect', args: ['--list-rules', '--github'] },
    {
      id: 'detect-github', verb: 'detect',
      setup: (ws) => fs.writeFileSync(
        path.join(ws, 'card.html'),
        '<div style="border-left: 4px solid #ff0000; border-radius: 10px">x</div>\n',
      ),
      args: ['--no-config', '--github', 'card.html'],
    },
    {
      id: 'detect-github-clean', verb: 'detect',
      setup: (ws) => fs.writeFileSync(path.join(ws, 'ok.css'), 'body { margin: 0; }\n'),
      args: ['--no-config', '--github', 'ok.css'],
    },
    {
      // One live file-level waiver, one stale file-level waiver, a partial
      // multi-rule line waiver, a stale next-line, a live next-line, and a
      // file-level `*` on a clean component. See
      // crates/detect/tests/fixtures/unused-ignores/.
      id: 'detect-unused-ignores', verb: 'detect',
      args: [
        '--no-design-system', '--json', '--report-unused-ignores',
        '<REPO>/crates/detect/tests/fixtures/unused-ignores/page.html',
        '<REPO>/crates/detect/tests/fixtures/unused-ignores/brand.css',
        '<REPO>/crates/detect/tests/fixtures/unused-ignores/Quiet.tsx',
      ],
      isolateHome: false,
    },
    // --changed: the UI files git reports as changed.
    { id: 'detect-changed-json', verb: 'detect', setup: (ws) => stageChangedRepo(ws), args: ['--no-config', '--json', '--changed'] },
    { id: 'detect-changed-text', verb: 'detect', setup: (ws) => stageChangedRepo(ws), args: ['--no-config', '--changed'] },
    { id: 'detect-changed-clean', verb: 'detect', setup: (ws) => stageChangedRepo(ws, { dirty: false }), args: ['--no-config', '--changed'] },
    { id: 'detect-changed-clean-json', verb: 'detect', setup: (ws) => stageChangedRepo(ws, { dirty: false }), args: ['--no-config', '--json', '--changed'] },
    { id: 'detect-changed-not-a-repo', verb: 'detect', args: ['--json', '--changed'] },
    { id: 'detect-changed-with-target', verb: 'detect', setup: (ws) => stageChangedRepo(ws), args: ['--changed', 'src'] },
    { id: 'detect-sarif-json', verb: 'detect', args: ['--sarif', '--json'] },
    {
      id: 'detect-sarif', verb: 'detect',
      setup: (ws) => fs.writeFileSync(
        path.join(ws, 'card.html'),
        '<div style="border-left: 4px solid #ff0000; border-radius: 10px">x</div>\n',
      ),
      args: ['--no-config', '--sarif', 'card.html'],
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
      setup: (ws) => fs.writeFileSync(path.join(ws, 'ok.css'), 'body { margin: 0; }\n'),
      args: ['--no-config', '--sarif', 'ok.css'],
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
    { id: 'detect-missing-file', verb: 'detect', args: ['--no-config', 'does-not-exist.html'] },
    { id: 'detect-missing-file-json', verb: 'detect', args: ['--no-config', '--json', 'does-not-exist.html'] },
    // #711: a target that cannot be scanned forces exit 1, and that takes
    // precedence over findings from the targets that did scan.
    {
      id: 'detect-missing-file-with-findings', verb: 'detect',
      setup: (ws) => fs.writeFileSync(path.join(ws, 'card.css'), '.card { border-left: 4px solid #ff0000; border-radius: 10px; }\n'),
      args: ['--no-config', '--json', 'card.css', 'does-not-exist.html'],
    },
    // #1713: a clean target next to one that cannot be scanned prints no
    // `[]`, so the failed run cannot read as a clean one.
    {
      id: 'detect-missing-file-with-clean-json', verb: 'detect',
      setup: (ws) => fs.writeFileSync(path.join(ws, 'clean.html'), '<!doctype html><title>t</title><p>Hi</p>\n'),
      args: ['--no-config', '--json', 'clean.html', 'does-not-exist.html'],
    },
    {
      id: 'detect-unreadable-file-json', verb: 'detect', platforms: ['linux', 'darwin'],
      setup: (ws) => {
        const p = path.join(ws, 'locked.html');
        fs.writeFileSync(p, '<div style="border-left: 4px solid #ff0000">x</div>\n');
        fs.chmodSync(p, 0o000);
      },
      args: ['--no-config', '--json', 'locked.html'],
    },
    {
      // The readable file carries a rounded card so it produces a finding:
      // the point of the case is that a scanned target still reports next to
      // the unreadable one's error.
      id: 'detect-unreadable-file-in-dir', verb: 'detect', platforms: ['linux', 'darwin'],
      setup: (ws) => {
        const card = '<div style="border-left: 4px solid #ff0000; border-radius: 10px">x</div>\n';
        fs.writeFileSync(path.join(ws, 'a.html'), card);
        const p = path.join(ws, 'b.html');
        fs.writeFileSync(p, card);
        fs.chmodSync(p, 0o000);
      },
      args: ['--no-config', '--json', '.'],
    },
    { id: 'detect-unknown-flag', verb: 'detect', args: ['--bogus', 'a.css'], setup: (ws) => fs.writeFileSync(path.join(ws, 'a.css'), '.card { border-left: 4px solid #ff0000; border-radius: 10px; }\n') },
    { id: 'cli-help', verb: 'cli-help', args: [], env: { IMPECCABLE_HOME: '<WS>/impeccable-home' } },
    {
      id: 'cli-version', verb: 'cli-version', args: [],
      // A fixture skill dir keeps the golden off every release cadence.
      setup: (ws) => fs.writeFileSync(path.join(ws, 'SKILL.md'), '---\nname: impeccable\nversion: 9.9.9\n---\n'),
      env: { IMPECCABLE_SKILL_DIR: '<WS>' },
    },

    // Project config, DESIGN.md, inline ignores (detect-config workspace)
    { id: 'detect-config-page-json', verb: 'detect', workspace: 'detect-config', args: ['--json', 'src/page.html'] },
    { id: 'detect-config-page-text', verb: 'detect', workspace: 'detect-config', args: ['src/page.html'] },
    { id: 'detect-config-page-no-config', verb: 'detect', workspace: 'detect-config', args: ['--no-config', '--json', 'src/page.html'] },
    { id: 'detect-config-page-no-design-system', verb: 'detect', workspace: 'detect-config', args: ['--no-design-system', '--json', 'src/page.html'] },
    { id: 'detect-config-dir-json', verb: 'detect', workspace: 'detect-config', args: ['--json', 'src'] },
    { id: 'detect-config-dir-text', verb: 'detect', workspace: 'detect-config', args: ['src'] },
    { id: 'detect-config-dir-dot', verb: 'detect', workspace: 'detect-config', args: ['--json', '.'] },
    { id: 'detect-config-inline-json', verb: 'detect', workspace: 'detect-config', args: ['--json', 'src/inline.html'] },
    { id: 'detect-config-inline-disabled', verb: 'detect', workspace: 'detect-config', args: ['--no-inline-ignores', '--json', 'src/inline.html'] },
    { id: 'detect-config-css-json', verb: 'detect', workspace: 'detect-config', args: ['--json', 'src/styles.css'] },
    { id: 'detect-config-css-text', verb: 'detect', workspace: 'detect-config', args: ['src/styles.css'] },
    { id: 'detect-config-vendor-ignored', verb: 'detect', workspace: 'detect-config', args: ['--json', 'src/vendor/ignored.html'] },
    { id: 'detect-config-from-subdir', verb: 'detect', workspace: 'detect-config', cwd: 'src', args: ['--json', 'page.html'] },
    // detector.extensions in directory walks (#822)
    { id: 'detect-config-extensions-dir-json', verb: 'detect', workspace: 'detect-extensions', args: ['--json', '--no-design-system', 'app/views'] },
    { id: 'detect-config-extensions-file-json', verb: 'detect', workspace: 'detect-extensions', args: ['--json', '--no-design-system', 'app/views/first.html.erb'] },
    { id: 'detect-config-extensions-dir-no-config', verb: 'detect', workspace: 'detect-extensions', args: ['--no-config', '--json', 'app/views'] },
    // #884 with #795: a configured html-engine extension is not regex-only, so
    // the text run prints no note; without the config the same file goes to the
    // regex engine and is counted.
    { id: 'detect-config-extensions-dir-text', verb: 'detect', workspace: 'detect-extensions', args: ['--no-design-system', 'app/views'] },
    { id: 'detect-config-extensions-file-text-no-config', verb: 'detect', workspace: 'detect-extensions', args: ['--no-config', '--no-design-system', 'app/views/first.html.erb'] },
    // A file in one project must not pick up another project's DESIGN.md
    {
      id: 'detect-config-cross-project', verb: 'detect', workspace: 'detect-config',
      setup: (ws) => fs.writeFileSync(path.join(ws, '..', 'other.css'), '.card { border-left: 4px solid #ff0000; border-radius: 10px; }\n'),
      args: ['--json', '../other.css'],
    },

    // #1001: CSS var() fallbacks in a declared font stack are real design
    // system fonts, not variable names split at the fallback comma.
    {
      id: 'detect-design-font-var-fallback-json', verb: 'detect',
      setup: (ws) => {
        fs.writeFileSync(path.join(ws, 'package.json'), '{"name":"font-fallback"}\n');
        fs.writeFileSync(
          path.join(ws, 'DESIGN.md'),
          '---\ntypography:\n  body:\n    fontFamily: "var(--font-jakarta, \'Plus Jakarta Sans\'), ui-sans-serif, sans-serif"\n---\n# Typography\n',
        );
        fs.writeFileSync(
          path.join(ws, 'index.html'),
          '<style>body { font-family: \'Plus Jakarta Sans\', sans-serif; }</style>\n<p>Declared type</p>\n',
        );
      },
      args: ['--json', 'index.html'],
    },

    // `**/` must match root and nested paths without swallowing adjacent names.
    {
      id: 'detect-ignore-globstar-directory-boundary-json', verb: 'detect',
      setup: (ws) => {
        fs.writeFileSync(path.join(ws, 'package.json'), '{"name":"globstar-ignore"}\n');
        fs.mkdirSync(path.join(ws, 'docs'), { recursive: true });
        fs.mkdirSync(path.join(ws, '.impeccable'));
        fs.writeFileSync(
          path.join(ws, '.impeccable', 'config.json'),
          JSON.stringify({ detector: { ignoreFiles: ['**/index.html'] } }) + '\n',
        );
        const html = '<style>.card { border-left: 4px solid #ff0000; border-radius: 10px; }</style>\n<div class="card">Card</div>\n';
        for (const file of ['index.html', 'docs/index.html', 'safeindex.html', 'docs/safeindex.html']) {
          fs.writeFileSync(path.join(ws, file), html);
        }
      },
      args: ['--json', '.'],
    },

    // A DESIGN.md that declares a purple switches ai-color-palette's
    // purple/violet forms off for its project, in the static and the regex
    // engines alike, and text mode says so; a DESIGN.md without one changes
    // nothing (corpus decision r3-23-ai-color-palette-brand-hue).
    ...['purple', 'blue'].flatMap((hue) => ['json', 'text'].map((mode) => ({
      id: `detect-design-${hue}-${mode}`, verb: 'detect',
      setup: (ws) => stageBrandProject(ws, hue === 'purple' ? '#5c2d91' : '#1a4d8f'),
      args: mode === 'json' ? ['--json', 'src'] : ['src'],
    }))),

    {
      id: 'detect-fix-stub', verb: 'detect',
      args: ['--fix', '.'],
    },
  );

  return out;
}
