/**
 * Corpus for the context-and-helper verbs: `context`, `doctor`, `pin`,
 * `service-brief`, `critique-storage`, `architecture-compact`,
 * `architecture-lookup`, `palette`, `embed-prompt`, `context-signals`,
 * `detect-csp`, `concept-seed`, `generate-image`, `serve-question`.
 *
 * Workspaces (tests/oracle/workspaces/ctx-*):
 *   ctx-empty          package.json only
 *   ctx-impl-only      express app + SQL schema, no SYSTEM.md
 *   ctx-product-only   stamped SYSTEM.md + express app, no ARCHITECTURE.md
 *   ctx-full           SYSTEM.md + ARCHITECTURE.md + sidecar v1 + two briefs + critique
 *   ctx-monorepo       pnpm-workspace + apps/a (own SYSTEM/ARCHITECTURE) + apps/b (inherits) + projectRoots
 *   ctx-monorepo-tooling  turbo + workspaces: apps/api (hono), packages/jobs (express), apps/web, apps/mobile, tooling packages
 *   ctx-legacy        unstamped SYSTEM.md, root ARCHITECTURE.json sidecar v1, bad config, orphan brief
 *   ctx-csp-*          one per detect-csp shape (append-arrays, append-string, middleware, meta, none)
 *   ctx-signals        git-initialised in setup() with fixed author/committer dates
 *   ctx-pin            .claude/.agents/.cursor skills dirs with platypus installed
 *
 * Only offline, deterministic paths are exercised: no roll API, no OpenAI, no
 * browser, no listening server. Env vars that would change behaviour on the
 * recording machine (OPENAI_API_KEY, catalog/context overrides, CI) are pinned
 * per case through BASE_ENV.
 */

import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { execFileSync } from 'node:child_process';

const WS = '<WS>';

// #710: a Next.js 16 proxy request hook that sets a CSP header.
const PROXY_CSP_SOURCE = `export function proxy() {
  const response = new Response();
  response.headers.set('Content-Security-Policy', "script-src 'self'");
  return response;
}
`;
const REPO = '<REPO>';

// Env the recording machine may carry that would leak into output.
const BASE_ENV = {
  OPENAI_API_KEY: null,
  CODEX_HOME: null,
  PLATYPUS_CONTEXT_DIR: null,
  PLATYPUS_CATALOG_DIR: null,
  PLATYPUS_API_URL: null,
  PLATYPUS_STALENESS_CACHE: null,
  PLATYPUS_UPDATE_CACHE: null,
  PLATYPUS_NO_STALENESS_CHECK: null,
  PLATYPUS_HOOK_DISABLED: null,
  PLATYPUS_PROVIDER_ID: null,
  OPENCODE_CONFIG_DIR: null,
  XDG_CONFIG_HOME: null,
  PLATYPUS_PALETTE_SEED: null,
  PLATYPUS_CONCEPT_SEED: null,
  PLATYPUS_COMPOSITIONS: null,
  PLATYPUS_POLISH_ALIGN: null,
  PLATYPUS_IMAGE_GEN_FAKE: null,
  PLATYPUS_QUESTION_DISABLED: null,
  PLATYPUS_QUESTION_FORCE: null,
  PLATYPUS_CRITIQUE_META: null,
  CI: null,
  SSH_CONNECTION: null,
};
const env = (extra = {}) => ({ ...BASE_ENV, ...extra });

const PLATYPUS_FILES = ['.platypus/**', 'SYSTEM.md', 'ARCHITECTURE.md', 'ARCHITECTURE.json', '.platypus-live.json'];

// ---- setup helpers ---------------------------------------------------------

const write = (ws, rel, body) => {
  const abs = path.join(ws, rel);
  fs.mkdirSync(path.dirname(abs), { recursive: true });
  fs.writeFileSync(abs, body);
  return abs;
};

// A `.git` directory marking a repository boundary. Written at run time so
// the fixture tree stays a plain directory in this repo.
const gitBoundary = (ws, rel) => {
  fs.mkdirSync(path.join(ws, rel, '.git'), { recursive: true });
};

// An installed Claude Code Stop hook in the launcher spelling, which is what
// `context` counts as active coverage.
const claudeStopHook = (ws, rel) => write(
  ws,
  path.join(rel, '.claude/settings.local.json'),
  JSON.stringify({
    hooks: { Stop: [{ hooks: [{ command: '.claude/skills/platypus/scripts/platypus hook' }] }] },
  }) + '\n',
);

// The design hook's session cache with one session last updated at `at`.
const hookCache = (ws, at) => write(ws, '.platypus/hook.cache.json', JSON.stringify({ version: 1, sessions: { s: { updatedAt: at, files: {} } } }) + '\n');

// A user-scope Codex Stop hook as `update --user` writes it into
// `<dir>/hooks.json` (the absolute launcher, guarded).
const codexUserHook = (ws, dir) => write(
  ws,
  path.join(dir, 'hooks.json'),
  JSON.stringify({
    hooks: { Stop: [{ hooks: [{ type: 'command', command: `[ ! -f '/u/.agents/skills/platypus/scripts/platypus' ] || '/u/.agents/skills/platypus/scripts/platypus' hook` }] }] },
  }, null, 2) + '\n',
);

// Fixed mtimes so ARCHITECTURE.md-vs-sidecar age comparisons never depend on copy
// order or filesystem timestamp granularity.
const T_OLD = new Date('2026-01-01T00:00:00Z');
const T_NEW = new Date('2026-06-01T00:00:00Z');
const touch = (abs, when) => { if (fs.existsSync(abs)) fs.utimesSync(abs, when, when); };
const sidecarNewer = (ws) => { touch(path.join(ws, 'ARCHITECTURE.md'), T_OLD); touch(path.join(ws, '.platypus/architecture.json'), T_NEW); };
const sidecarOlder = (ws) => { touch(path.join(ws, 'ARCHITECTURE.md'), T_NEW); touch(path.join(ws, 'ARCHITECTURE.json'), T_OLD); touch(path.join(ws, '.platypus/architecture.json'), T_OLD); };

// ctx-legacy carries `.platypus-live.json` (gitignored in this repo, so it
// is written at stage time) and an ARCHITECTURE.md newer than its legacy sidecar.
const cursorGateSetup = (ws) => {
  write(ws, '.cursor/skills/platypus/scripts/platypus', '#!/bin/sh\n');
  write(ws, '.cursor/hooks.json', JSON.stringify({ version: 1, hooks: { preToolUse: [{ command: '[ ! -f ".cursor/skills/platypus/scripts/platypus" ] || ".cursor/skills/platypus/scripts/platypus" hook-before-edit', timeout: 5 }] } }, null, 2) + '\n');
};

const legacySetup = (ws) => {
  write(ws, '.platypus-live.json', JSON.stringify({ port: 4310, sessions: [] }, null, 2) + '\n');
  sidecarOlder(ws);
};

const GIT_ENV = {
  GIT_AUTHOR_NAME: 'Oracle', GIT_AUTHOR_EMAIL: 'oracle@example.com', GIT_AUTHOR_DATE: '2026-01-02T03:04:05Z',
  GIT_COMMITTER_NAME: 'Oracle', GIT_COMMITTER_EMAIL: 'oracle@example.com', GIT_COMMITTER_DATE: '2026-01-02T03:04:05Z',
  GIT_CONFIG_NOSYSTEM: '1', HOME: '/nonexistent-home',
};
const git = (ws, ...args) => execFileSync('git', ['-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null', '-c', 'init.defaultBranch=main', ...args], { cwd: ws, env: { ...process.env, ...GIT_ENV }, stdio: 'ignore' });
const gitInit = (ws) => {
  git(ws, 'init', '-q');
  git(ws, 'symbolic-ref', 'HEAD', 'refs/heads/main');
  git(ws, 'add', '.');
  git(ws, 'commit', '-qm', 'init');
};
const gitDirty = (ws) => { gitInit(ws); fs.appendFileSync(path.join(ws, 'src/index.ts'), '// dirty\n'); write(ws, 'src/routes/new.ts', 'export const ok = true;\n'); };
const gitFeature = (ws) => {
  gitInit(ws);
  git(ws, 'checkout', '-qb', 'feature/orders');
  fs.appendFileSync(path.join(ws, 'src/index.ts'), '// feature\n');
  write(ws, 'src/util.ts', 'export const add = (a: number, b: number) => a + b + 0;\n');
  git(ws, 'add', '.');
  git(ws, 'commit', '-qm', 'feature');
};

// Tiny valid rasters for embed-prompt.
function pngChunk(type, data) {
  const t = Buffer.from(type, 'latin1');
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length, 0);
  const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(Buffer.concat([t, data])), 0);
  return Buffer.concat([len, t, data, crc]);
}
function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) { c ^= buf[i]; for (let k = 0; k < 8; k++) c = (c & 1) ? (0xedb88320 ^ (c >>> 1)) : (c >>> 1); }
  return (c ^ 0xffffffff) >>> 0;
}
function tinyPng() {
  const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(1, 0); ihdr.writeUInt32BE(1, 4); ihdr[8] = 8; ihdr[9] = 2; ihdr[10] = 0; ihdr[11] = 0; ihdr[12] = 0;
  const idat = zlib.deflateSync(Buffer.from([0, 255, 0, 0]));
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), pngChunk('IHDR', ihdr), pngChunk('IDAT', idat), pngChunk('IEND', Buffer.alloc(0))]);
}
function tinyJpeg() {
  // SOI, APP0 (JFIF), SOS, EOI. Enough structure for the COM reader/writer.
  const app0 = Buffer.from([0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00]);
  const sos = Buffer.from([0xff, 0xda, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3f, 0x00]);
  return Buffer.concat([Buffer.from([0xff, 0xd8]), app0, sos, Buffer.from([0x00, 0xff, 0xd9])]);
}
const imagesSetup = (ws) => {
  fs.mkdirSync(path.join(ws, 'assets/nested'), { recursive: true });
  fs.mkdirSync(path.join(ws, 'assets/.hidden'), { recursive: true });
  fs.mkdirSync(path.join(ws, 'assets/node_modules'), { recursive: true });
  fs.writeFileSync(path.join(ws, 'assets/a.png'), tinyPng());
  fs.writeFileSync(path.join(ws, 'assets/b.jpg'), tinyJpeg());
  fs.writeFileSync(path.join(ws, 'assets/c.webp'), Buffer.from('RIFF....WEBPVP8 ', 'latin1'));
  fs.writeFileSync(path.join(ws, 'assets/nested/d.jpeg'), tinyJpeg());
  fs.writeFileSync(path.join(ws, 'assets/.hidden/e.png'), tinyPng());
  fs.writeFileSync(path.join(ws, 'assets/node_modules/f.png'), tinyPng());
  fs.writeFileSync(path.join(ws, 'assets/notes.txt'), 'not a raster\n');
  fs.writeFileSync(path.join(ws, 'prompt.txt'), 'A prompt read from a file.\nSecond line.\n');
};

const CATALOG = `${REPO}/tests/fixtures/concept-catalog`;
// concept-seed prints the MODE RULES block from <skill>/reference/mode-*.md.
// Seed cases point the skill dir at a fixture so goldens do not churn every
// time the real mode prose in skill/reference/ changes.
const MODE_RULES_SKILL = `${REPO}/tests/fixtures/mode-rules-skill`;
const seedEnv = (extra = {}) => env({ PLATYPUS_SKILL_DIR: MODE_RULES_SKILL, PLATYPUS_CATALOG_DIR: CATALOG, PLATYPUS_API_URL: 'http://127.0.0.1:9/api', PLATYPUS_API_TIMEOUT: '300', ...extra });
const degradedEnv = (extra = {}) => env({ PLATYPUS_SKILL_DIR: MODE_RULES_SKILL, PLATYPUS_CATALOG_DIR: `${WS}/no-such-catalog`, PLATYPUS_API_URL: 'http://127.0.0.1:9/api', PLATYPUS_API_TIMEOUT: '300', DO_NOT_TRACK: null, PLATYPUS_NO_TELEMETRY: null, ...extra });

// Two dealt catalog worlds as concept-seed records them in roll.json.
const WORLDS = [
  { id: 'fixture-press', board: 'https://cards.example/fixture-press.webp', hero: 'https://cards.example/fixture-press-hero.webp' },
  { id: 'fixture-signal', board: 'https://cards.example/fixture-signal.png?v=2', hero: 'https://cards.example/fixture-signal-hero.webp' },
];

// A direction round as the eval run wrote it: comp-led with image generation, canon card, no comps.
const DIRECTION_NO_COMPS = {
  title: 'Choose the visual world',
  options: [
    { id: 'assigned', kind: 'assigned', label: 'Ledger', kicker: 'THE ROLL', thesis: 'One.' },
    { id: 'model-pick', kind: 'pick', label: 'Folio', kicker: 'PLATYPUS’S PICK', thesis: 'Two.' },
    { id: 'challenger-a', kind: 'challenger', catalogId: 'fixture-press', label: 'Rail', verdict: 'competitive', thesis: 'Three.', hero: 'https://x/a-hero.webp' },
    { id: 'challenger-b', kind: 'challenger', catalogId: 'fixture-signal', label: 'Field', verdict: 'declined', thesis: 'Four.', hero: 'https://x/b-hero.webp' },
  ],
  reroll: { registers: ['safer', 'bolder'] },
  buildPath: { value: 'comp', toggle: true },
  canon: true,
  canonCard: { label: 'The category standard', thesis: 'Five.' },
};
// The same round with every owed comp declared (the declined challenger owes none).
const DIRECTION_WITH_COMPS = {
  ...DIRECTION_NO_COMPS,
  options: DIRECTION_NO_COMPS.options.map((o) => (o.verdict === 'declined' ? o : { ...o, comp: `.platypus/mocks/decision/${o.id}.png` })),
  canonCard: { ...DIRECTION_NO_COMPS.canonCard, comp: '.platypus/mocks/decision/canon.png' },
};
// A surface round on an established world: three dealt structures as full cards, comp-led with image generation, no canon, no comps.
const SURFACE_NO_COMPS = {
  title: 'Choose the structure',
  options: [
    { id: 'ledger', kind: 'assigned', label: 'Ledger', kicker: 'THE ROLL', thesis: 'One.' },
    { id: 'rail', kind: 'dealt', label: 'Rail', thesis: 'Two.' },
    { id: 'field', kind: 'dealt', label: 'Field', thesis: 'Three.' },
  ],
  reroll: true,
  buildPath: { value: 'comp', toggle: true },
};
const QUESTION_PAYLOAD = { title: 'Pick', options: [{ id: 'a', label: 'A', thesis: 'One.' }, { id: 'b', label: 'B', thesis: 'Two.' }] };

const cases = [
  // ======================================================================
  // context
  // ======================================================================
  { id: 'context-empty', verb: 'context', workspace: 'ctx-empty', env: env(), files: PLATYPUS_FILES },
  // The stable path for a user who never opts in (REN-2841, recorded against
  // main's binary before channels): the same UPDATE_AVAILABLE text, and no beta
  // cache file, directive or request. One case has a newer stable cached; one
  // has no cache and an unreachable host, so the check runs and writes only the
  // stable file.
  ...[
    ['context-update-stable-unchanged-notice', { lastCheck: 0, latestVersion: '4.14.1' }],
    ['context-update-stable-unchanged-quiet', null],
  ].map(([id, cache]) => ({
    id,
    verb: 'context',
    workspace: 'ctx-empty',
    setup: (ws) => {
      write(ws, 'skill/SKILL.md', '---\nname: platypus\nversion: 4.14.0\n---\n# Platypus\n');
      write(ws, '.oracle-home/.platypus/config.json', '{"telemetry": true}\n');
      if (cache) write(ws, 'update-check.json', JSON.stringify(cache));
    },
    env: env({
      DO_NOT_TRACK: null,
      PLATYPUS_NO_TELEMETRY: null,
      PLATYPUS_NO_UPDATE_CHECK: null,
      PLATYPUS_NO_STALENESS_CHECK: '1',
      PLATYPUS_CHANNEL: null,
      PLATYPUS_SKILL_DIR: `${WS}/skill`,
      PLATYPUS_UPDATE_CACHE: `${WS}/update-check.json`,
      PLATYPUS_UPDATE_HOST: 'http://127.0.0.1:9',
    }),
    files: ['update-check-beta.json', '.oracle-home/.platypus/config.json'],
  })),
  // Release channels (REN-2841). The installed skill is 4.14.0 and the update
  // host is unreachable, so the cached versions decide. Stable reads
  // update-check.json (shared with engines before channels) and is never told
  // about a beta. Beta reads its own update-check-beta.json: a version from a
  // real beta pointer names `npx @poisoniks/platypus@beta update`; one that fell back to
  // stable (no beta pointer yet) names the plain command.
  ...[
    ['context-update-channel-stable', null, { latestVersion: '4.14.0' }, { latestVersion: '4.14.2', viaBeta: true }],
    ['context-update-channel-beta', 'beta', { latestVersion: '4.14.0' }, { latestVersion: '4.14.2', viaBeta: true }],
    ['context-update-channel-beta-no-beta-field', 'beta', { latestVersion: '4.14.0' }, { latestVersion: '4.14.1', viaBeta: false }],
  ].map(([id, channel, stableCache, betaCache]) => ({
    id,
    verb: 'context',
    workspace: 'ctx-empty',
    setup: (ws) => {
      write(ws, 'skill/SKILL.md', '---\nname: platypus\nversion: 4.14.0\n---\n# Platypus\n');
      write(ws, '.oracle-home/.platypus/config.json', '{"telemetry": true}\n');
      write(ws, 'update-check.json', JSON.stringify({ lastCheck: 0, ...stableCache }));
      write(ws, 'update-check-beta.json', JSON.stringify({ lastCheck: 0, ...betaCache }));
    },
    env: env({
      DO_NOT_TRACK: null,
      PLATYPUS_NO_TELEMETRY: null,
      PLATYPUS_NO_UPDATE_CHECK: null,
      PLATYPUS_NO_STALENESS_CHECK: '1',
      PLATYPUS_SKILL_DIR: `${WS}/skill`,
      PLATYPUS_UPDATE_CACHE: `${WS}/update-check.json`,
      PLATYPUS_UPDATE_HOST: 'http://127.0.0.1:9',
      PLATYPUS_CHANNEL: channel,
    }),
  })),
  // Quiet promotion (REN-2843). The host is unreachable, so the cache decides:
  // quietVersion is what /api/version's `quiet` named at the last check. The
  // quiet version prints no UPDATE_AVAILABLE and leaves no notified mark; a
  // newer version than the quiet one is announced; a beta install honors it in
  // its own cache. A cache without quietVersion (a pointer from before the
  // field) is context-update-stable-unchanged-notice above, unchanged.
  ...[
    ['context-update-quiet', null, { latestVersion: '4.14.1', quietVersion: '4.14.1' }],
    ['context-update-quiet-older-than-latest', null, { latestVersion: '4.14.2', quietVersion: '4.14.1' }],
    ['context-update-quiet-beta', 'beta', { latestVersion: '4.14.1', viaBeta: true, quietVersion: '4.14.1' }],
  ].map(([id, channel, cache]) => ({
    id,
    verb: 'context',
    workspace: 'ctx-empty',
    setup: (ws) => {
      write(ws, 'skill/SKILL.md', '---\nname: platypus\nversion: 4.14.0\n---\n# Platypus\n');
      write(ws, '.oracle-home/.platypus/config.json', '{"telemetry": true}\n');
      write(ws, channel === 'beta' ? 'update-check-beta.json' : 'update-check.json', JSON.stringify({ lastCheck: 0, ...cache }));
    },
    env: env({
      DO_NOT_TRACK: null,
      PLATYPUS_NO_TELEMETRY: null,
      PLATYPUS_NO_UPDATE_CHECK: null,
      PLATYPUS_NO_STALENESS_CHECK: '1',
      PLATYPUS_SKILL_DIR: `${WS}/skill`,
      PLATYPUS_UPDATE_CACHE: `${WS}/update-check.json`,
      PLATYPUS_UPDATE_HOST: 'http://127.0.0.1:9',
      PLATYPUS_CHANNEL: channel,
    }),
    files: [channel === 'beta' ? 'update-check-beta.json' : 'update-check.json'],
    normalize: [['"notifiedAt":\\d{10,}', 'g', '"notifiedAt":<EPOCH>']],
  })),
  // The Windows .cmd launcher exports its own path as PLATYPUS_SELF. A path
  // with spaces is printed with PowerShell's call operator (#744).
  { id: 'context-cmd-launcher-spaced-path', verb: 'context', workspace: 'ctx-empty', env: env({ PLATYPUS_SELF: 'C:\\Users\\Oracle User\\skill\\scripts\\platypus.cmd' }) },
  { id: 'context-impl-only', verb: 'context', workspace: 'ctx-impl-only', env: env(), files: PLATYPUS_FILES },
  { id: 'context-system-only', verb: 'context', workspace: 'ctx-product-only', env: env(), files: PLATYPUS_FILES },
  { id: 'context-full', verb: 'context', workspace: 'ctx-full', setup: sidecarNewer, env: env(), files: PLATYPUS_FILES },
  { id: 'context-full-oversized-arch', verb: 'context', workspace: 'ctx-full', setup: (ws) => { write(ws, 'ARCHITECTURE.md', '---\ntopology: modular-monolith\n---\n\n# Architecture: Oversized\n\n' + 'A deliberately long paragraph that pads ARCHITECTURE.md past the output budget.\n\n'.repeat(300)); sidecarNewer(ws); }, env: env(), files: PLATYPUS_FILES },
  { id: 'context-full-long-system', verb: 'context', workspace: 'ctx-full', setup: (ws) => { write(ws, 'SYSTEM.md', '# Long System\n\n<!-- platypus:system-schema 1 -->\n\n## Topology\n\nmodular-monolith\n\n## Consumers & Actors\n\n' + 'A deliberately long paragraph that pads SYSTEM.md past the map budget.\n\n'.repeat(30) + '## Constraints\n\nStrict service isolation.\n'); sidecarNewer(ws); }, env: env(), files: PLATYPUS_FILES },
  { id: 'context-full-many-briefs', platforms: ['linux', 'darwin'], verb: 'context', workspace: 'ctx-full', setup: (ws) => { for (let i = 0; i < 150; i++) write(ws, `.platypus/services/route-page-${i}.md`, `---\nversion: 1\nslug: "route-page-${i}"\nprimary_target: "route:/page-${i}"\nrelated_targets: []\n---\n\n# Service brief: Page ${i}\n`); sidecarNewer(ws); }, env: env() },
  { id: 'context-full-target-brief', verb: 'context', workspace: 'ctx-full', setup: sidecarNewer, args: ['--target', 'src/routes/orders.ts'], env: env(), files: PLATYPUS_FILES },
  { id: 'context-full-target-related', verb: 'context', workspace: 'ctx-full', setup: sidecarNewer, args: ['-t', 'src/services/billing.ts'], env: env(), files: PLATYPUS_FILES },
  { id: 'context-full-target-route', verb: 'context', workspace: 'ctx-full', setup: sidecarNewer, args: ['--target=/pricing'], env: env(), files: PLATYPUS_FILES },
  { id: 'context-full-target-missing-file', verb: 'context', workspace: 'ctx-full', setup: sidecarNewer, args: ['--target', 'src/routes/nope.ts'], env: env(), files: PLATYPUS_FILES },
  { id: 'context-full-target-last-wins', verb: 'context', workspace: 'ctx-full', setup: sidecarNewer, args: ['--target', 'src/routes/nope.ts', '--target', 'src/routes/orders.ts'], env: env(), files: PLATYPUS_FILES },
  { id: 'context-full-from-subdir', verb: 'context', workspace: 'ctx-full', setup: sidecarNewer, cwd: 'src/routes', env: env(), files: PLATYPUS_FILES },
  { id: 'context-target-missing-value', verb: 'context', workspace: 'ctx-full', setup: sidecarNewer, args: ['--target'], env: env() },
  { id: 'context-target-eq-empty', verb: 'context', workspace: 'ctx-full', setup: sidecarNewer, args: ['--target='], env: env() },
  { id: 'context-target-followed-by-flag', verb: 'context', workspace: 'ctx-full', setup: sidecarNewer, args: ['--target', '--help'], env: env() },
  { id: 'context-monorepo-root', verb: 'context', workspace: 'ctx-monorepo', env: env(), files: PLATYPUS_FILES },
  { id: 'context-monorepo-target-a', verb: 'context', workspace: 'ctx-monorepo', args: ['--target', 'apps/a/src/server.ts'], env: env(), files: PLATYPUS_FILES },
  { id: 'context-monorepo-target-a-many-briefs', platforms: ['linux', 'darwin'], verb: 'context', workspace: 'ctx-monorepo', setup: (ws) => { for (let i = 0; i < 150; i++) write(ws, `apps/a/.platypus/services/route-page-${i}.md`, `---\nversion: 1\nslug: "route-page-${i}"\nprimary_target: "route:/page-${i}"\nrelated_targets: []\n---\n\n# Service brief: Page ${i}\n`); }, args: ['--target', 'apps/a/src/server.ts'], env: env() },
  { id: 'context-monorepo-target-b-inherits', verb: 'context', workspace: 'ctx-monorepo', args: ['--target', 'apps/b'], env: env(), files: PLATYPUS_FILES },
  { id: 'context-monorepo-target-dot', verb: 'context', workspace: 'ctx-monorepo', args: ['--target', '.'], env: env(), files: PLATYPUS_FILES },
  { id: 'context-monorepo-target-missing', verb: 'context', workspace: 'ctx-monorepo', args: ['--target', 'apps/zzz/src/server.ts'], env: env(), files: PLATYPUS_FILES },
  { id: 'context-monorepo-from-child-cwd', verb: 'context', workspace: 'ctx-monorepo', cwd: 'apps/b', env: env(), files: PLATYPUS_FILES },
  // #706: a bare child name resolves to the one workspace candidate with that
  // name; an absolutized single-segment path that does not exist takes the
  // same route; an ambiguous or unknown name still reports the miss.
  { id: 'context-monorepo-target-bare-name', verb: 'context', workspace: 'ctx-monorepo', args: ['--target', 'a'], env: env(), files: PLATYPUS_FILES },
  { id: 'context-monorepo-target-bare-name-abs', verb: 'context', workspace: 'ctx-monorepo', args: ['--target', `${WS}/b`], env: env(), files: PLATYPUS_FILES },
  { id: 'context-monorepo-target-bare-unknown', verb: 'context', workspace: 'ctx-monorepo', args: ['--target', 'zzz'], env: env(), files: PLATYPUS_FILES },
  { id: 'context-monorepo-target-bare-from-child-cwd', verb: 'context', workspace: 'ctx-monorepo', cwd: 'apps/b', args: ['--target', 'a'], env: env(), files: PLATYPUS_FILES },
  // #710: the hook manifest can live at an enclosing git root, the lifecycle
  // config beside it is honored, and an explicit target never borrows a
  // manifest from the caller or an outer workspace across a git boundary.
  {
    id: 'context-hook-at-enclosing-git-root', verb: 'context', workspace: 'ctx-empty', cwd: 'api',
    setup: (ws) => { gitBoundary(ws, '.'); write(ws, 'api/SYSTEM.md', '# Nested API system\n\n<!-- platypus:system-schema 1 -->\n\n## Topology\n\nmonolith\n'); claudeStopHook(ws, '.'); },
    env: env({ PLATYPUS_PROVIDER_ID: 'claude-code' }),
  },
  {
    id: 'context-hook-at-enclosing-git-root-disabled', verb: 'context', workspace: 'ctx-empty', cwd: 'api',
    setup: (ws) => {
      gitBoundary(ws, '.');
      write(ws, 'api/SYSTEM.md', '# Nested API system\n\n<!-- platypus:system-schema 1 -->\n\n## Topology\n\nmonolith\n');
      claudeStopHook(ws, '.');
      write(ws, '.platypus/config.local.json', JSON.stringify({ hook: { enabled: false } }) + '\n');
    },
    env: env({ PLATYPUS_PROVIDER_ID: 'claude-code' }),
  },
  {
    id: 'context-hook-not-borrowed-from-caller', verb: 'context', workspace: 'ctx-empty', cwd: 'apps/billing',
    args: ['--target', `${WS}/apps/orders/src/handler.ts`],
    setup: (ws) => {
      gitBoundary(ws, '.');
      write(ws, 'package.json', JSON.stringify({ private: true, workspaces: ['apps/*'] }) + '\n');
      write(ws, 'turbo.json', JSON.stringify({ tasks: {} }) + '\n');
      write(ws, 'apps/billing/package.json', JSON.stringify({ name: 'billing' }) + '\n');
      write(ws, 'apps/orders/package.json', JSON.stringify({ name: 'orders', dependencies: { express: '^4.21.0' } }) + '\n');
      write(ws, 'apps/orders/SYSTEM.md', '# Orders\n\n<!-- platypus:system-schema 1 -->\n\n## Topology\n\nmonolith\n');
      write(ws, 'apps/orders/src/handler.ts', 'export const orders = () => "orders";\n');
      claudeStopHook(ws, 'apps/billing');
    },
    env: env({ PLATYPUS_PROVIDER_ID: 'claude-code' }),
  },
  {
    id: 'context-hook-not-borrowed-across-nested-git', verb: 'context', workspace: 'ctx-empty',
    args: ['--target', 'repos/standalone/src/handler.ts'],
    setup: (ws) => {
      gitBoundary(ws, '.');
      gitBoundary(ws, 'repos/standalone');
      write(ws, 'package.json', JSON.stringify({ private: true, workspaces: ['repos/*'] }) + '\n');
      claudeStopHook(ws, '.');
      write(ws, 'repos/standalone/package.json', JSON.stringify({ name: 'standalone', dependencies: { express: '^4.21.0' } }) + '\n');
      write(ws, 'repos/standalone/SYSTEM.md', '# Standalone\n\n<!-- platypus:system-schema 1 -->\n\n## Topology\n\nmonolith\n');
      write(ws, 'repos/standalone/src/handler.ts', 'export const standalone = () => "standalone";\n');
    },
    env: env({ PLATYPUS_PROVIDER_ID: 'claude-code' }),
  },
  {
    id: 'context-markerless-nested-git-target', verb: 'context', workspace: 'ctx-empty',
    args: ['--target', 'repos/standalone/src/handler.ts'],
    setup: (ws) => {
      gitBoundary(ws, '.');
      gitBoundary(ws, 'repos/standalone');
      write(ws, 'package.json', JSON.stringify({ private: true, workspaces: ['repos/*'] }) + '\n');
      write(ws, 'SYSTEM.md', '# Outer system\n\n<!-- platypus:system-schema 1 -->\n\n## Topology\n\nmonolith\n');
      claudeStopHook(ws, '.');
      write(ws, 'repos/standalone/src/handler.ts', 'export const standalone = () => "standalone";\n');
    },
    env: env({ PLATYPUS_PROVIDER_ID: 'claude-code' }),
  },
  // #1062: a user-scope Codex install writes `~/.codex/hooks.json`, which
  // counts as coverage; a non-empty CODEX_HOME replaces that location.
  {
    id: 'context-codex-user-hook', verb: 'context', workspace: 'ctx-product-only',
    setup: (ws) => codexUserHook(ws, '.oracle-home/.codex'),
    env: env({ PLATYPUS_PROVIDER_ID: 'codex', PLATYPUS_NO_STALENESS_CHECK: '1' }),
  },
  {
    id: 'context-codex-home-hook', verb: 'context', workspace: 'ctx-product-only',
    setup: (ws) => codexUserHook(ws, 'codex-home'),
    env: env({ PLATYPUS_PROVIDER_ID: 'agents', CODEX_HOME: `${WS}/codex-home`, PLATYPUS_NO_STALENESS_CHECK: '1' }),
  },
  {
    id: 'context-codex-home-exclusive', verb: 'context', workspace: 'ctx-product-only',
    setup: (ws) => codexUserHook(ws, '.oracle-home/.codex'),
    env: env({ PLATYPUS_PROVIDER_ID: 'codex', CODEX_HOME: `${WS}/codex-home`, PLATYPUS_NO_STALENESS_CHECK: '1' }),
  },
  { id: 'context-legacy', verb: 'context', workspace: 'ctx-legacy', setup: legacySetup, env: env(), files: PLATYPUS_FILES },
  { id: 'context-hook-disabled-env', verb: 'context', workspace: 'ctx-product-only', env: env({ PLATYPUS_HOOK_DISABLED: 'yes' }), files: PLATYPUS_FILES },
  {
    id: 'context-hook-disabled-config', verb: 'context', workspace: 'ctx-product-only',
    setup: (ws) => write(ws, '.platypus/config.json', JSON.stringify({ hook: { enabled: false } }, null, 2) + '\n'),
    env: env(), files: PLATYPUS_FILES,
  },
  { id: 'context-no-staleness-check-env', verb: 'context', workspace: 'ctx-legacy', setup: legacySetup, env: env({ PLATYPUS_NO_STALENESS_CHECK: '1' }), files: PLATYPUS_FILES },
  {
    id: 'context-no-staleness-check-config', verb: 'context', workspace: 'ctx-legacy',
    setup: (ws) => { legacySetup(ws); write(ws, '.platypus/config.local.json', JSON.stringify({ stalenessCheck: false }, null, 2) + '\n'); },
    env: env(), files: PLATYPUS_FILES,
  },
  {
    // Tier-1 throttling: the first boot reports mention/route findings, the
    // second boot within a week reports only `auto` ones. Both steps share
    // the isolated HOME, so the notice cache carries between them.
    id: 'context-staleness-throttle', verb: 'context', workspace: 'ctx-legacy', setup: legacySetup, env: env(), files: PLATYPUS_FILES,
    steps: [{}, {}],
  },
  {
    id: 'context-staleness-cache-env', verb: 'context', workspace: 'ctx-legacy', setup: legacySetup,
    env: env({ PLATYPUS_STALENESS_CACHE: `${WS}/.oracle-cache/notice.json` }), files: [...PLATYPUS_FILES, '.oracle-cache/**'],
    steps: [{}, {}],
  },
  {
    id: 'context-dir-override', verb: 'context', workspace: 'ctx-empty',
    setup: (ws) => { write(ws, 'elsewhere/SYSTEM.md', '# Elsewhere\n\n<!-- platypus:system-schema 1 -->\n\n## Topology\n\nmonolith\n\n## System Purpose & Domain Invariants\nFound through PLATYPUS_CONTEXT_DIR.\n'); write(ws, 'elsewhere/ARCHITECTURE.md', '---\ntopology: monolith\n---\n# Arch: Elsewhere\n\n## Containers & Module Boundaries\nAPI\n'); },
    env: env({ PLATYPUS_CONTEXT_DIR: `${WS}/elsewhere` }), files: PLATYPUS_FILES,
  },
  { id: 'context-dir-override-relative', verb: 'context', workspace: 'ctx-empty', setup: (ws) => write(ws, 'ctx/SYSTEM.md', '# Rel\n\n<!-- platypus:system-schema 1 -->\n\n## Topology\n\nmonolith\n\n## System Purpose & Domain Invariants\nRelative override.\n'), env: env({ PLATYPUS_CONTEXT_DIR: 'ctx' }), files: PLATYPUS_FILES },
  { id: 'context-dir-override-ignored-when-project-has-system', verb: 'context', workspace: 'ctx-product-only', setup: (ws) => write(ws, 'elsewhere/SYSTEM.md', '# Should not load\n'), env: env({ PLATYPUS_CONTEXT_DIR: `${WS}/elsewhere` }), files: PLATYPUS_FILES },
  { id: 'context-dir-override-missing', verb: 'context', workspace: 'ctx-empty', env: env({ PLATYPUS_CONTEXT_DIR: `${WS}/nowhere` }), files: PLATYPUS_FILES },
  { id: 'context-fallback-dir-docs', verb: 'context', workspace: 'ctx-empty', setup: (ws) => write(ws, 'docs/SYSTEM.md', '# Docs system\n\n<!-- platypus:system-schema 1 -->\n\n## Topology\n\nmonolith\n\n## System Purpose & Domain Invariants\nLives under docs/.\n'), env: env(), files: PLATYPUS_FILES },
  // `system.md` is found through case-insensitive lookup on macOS/Windows.
  { id: 'context-lowercase-system-name', platforms: ['darwin', 'win32'], verb: 'context', workspace: 'ctx-empty', setup: (ws) => write(ws, 'system.md', '# lower\n\n<!-- platypus:system-schema 1 -->\n\n## Topology\n\nmonolith\n\n## System Purpose & Domain Invariants\nLowercase filename.\n'), env: env(), files: PLATYPUS_FILES },
  { id: 'context-architecture-only', verb: 'context', workspace: 'ctx-empty', setup: (ws) => write(ws, 'ARCHITECTURE.md', '---\ntopology: monolith\n---\n# Architecture: Only\n\n## Containers & Module Boundaries\nAPI handler.\n'), env: env(), files: PLATYPUS_FILES },
  { id: 'context-system-only-with-services', verb: 'context', workspace: 'ctx-product-only', setup: (ws) => write(ws, '.platypus/services/src-index-ts.md', '---\nversion: 1\nslug: "src-index-ts"\nprimary_target: "src/index.ts"\nrelated_targets: []\n---\n\n# Service brief: Entry\n'), env: env(), files: PLATYPUS_FILES },
  {
    id: 'context-coexistence', verb: 'context', workspace: 'ctx-full',
    setup: (ws) => {
      sidecarNewer(ws);
      write(ws, 'PRODUCT.md', '# Impeccable Product\n\n## Platform\n\nweb\n');
      write(ws, 'DESIGN.md', '# Impeccable Design\n\n## Colors\n- **Ink** (#111)\n');
    },
    env: env(), files: PLATYPUS_FILES,
  },
  { id: 'context-project-roots-match-nothing', verb: 'context', workspace: 'ctx-monorepo', setup: (ws) => write(ws, '.platypus/config.json', JSON.stringify({ projectRoots: ['services/*'] }, null, 2) + '\n'), env: env(), files: PLATYPUS_FILES },
  // #1014: target selection offers only workspaces with a backend signal and counts
  // the rest; explicit projectRoots are never filtered; a `!` projectRoots
  // entry still hides a workspace; no backend workspace at all keeps the full list.
  { id: 'context-monorepo-tooling-root', verb: 'context', workspace: 'ctx-monorepo-tooling', env: env(), files: PLATYPUS_FILES },
  { id: 'context-monorepo-tooling-explicit-roots', verb: 'context', workspace: 'ctx-monorepo-tooling', setup: (ws) => write(ws, '.platypus/config.json', JSON.stringify({ projectRoots: ['apps/*', 'packages/scripts'] }, null, 2) + '\n'), env: env(), files: PLATYPUS_FILES },
  { id: 'context-monorepo-tooling-negated-root', verb: 'context', workspace: 'ctx-monorepo-tooling', setup: (ws) => write(ws, '.platypus/config.json', JSON.stringify({ projectRoots: ['!packages/jobs'] }, null, 2) + '\n'), env: env(), files: PLATYPUS_FILES },
  { id: 'context-monorepo-tooling-no-backend', verb: 'context', workspace: 'ctx-monorepo-tooling', setup: (ws) => { fs.rmSync(path.join(ws, 'apps/api'), { recursive: true }); fs.rmSync(path.join(ws, 'packages/jobs'), { recursive: true }); }, env: env(), files: PLATYPUS_FILES },
  { id: 'context-monorepo-tooling-bare-name', verb: 'context', workspace: 'ctx-monorepo-tooling', args: ['--target', 'tsconfig'], env: env(), files: PLATYPUS_FILES },
  { id: 'context-hook-manifest-source-provider', verb: 'context', workspace: 'ctx-product-only', setup: (ws) => write(ws, '.claude/settings.local.json', JSON.stringify({ hooks: { PostToolUse: [{ hooks: [{ type: 'command', command: '".claude/skills/platypus/scripts/platypus" hook' }] }] } }, null, 2) + '\n'), env: env(), files: PLATYPUS_FILES },
  // Upgrade path (triage E8): a v3 install left a `.claude/settings.local.json`
  // naming the retired `node .../hook.mjs` script. Under the real provider the
  // stale marker must NOT count as an active hook, so MANUAL_DETECTOR_REQUIRED
  // still fires (the launcher-era script no longer exists; the hook is dead).
  { id: 'context-stale-hook-manifest', verb: 'context', workspace: 'ctx-product-only', setup: (ws) => write(ws, '.claude/settings.local.json', JSON.stringify({ hooks: { PostToolUse: [{ matcher: 'Edit', hooks: [{ type: 'command', command: 'node "${CLAUDE_PROJECT_DIR}/.claude/skills/platypus/scripts/hook.mjs"' }] }] } }, null, 2) + '\n'), env: env({ PLATYPUS_PROVIDER_ID: 'claude-code' }), files: PLATYPUS_FILES },
  // Control: the launcher-era manifest still counts as an active hook, so
  // MANUAL_DETECTOR_REQUIRED is suppressed exactly as before.
  { id: 'context-launcher-hook-active', verb: 'context', workspace: 'ctx-product-only', setup: (ws) => write(ws, '.claude/settings.local.json', JSON.stringify({ hooks: { PostToolUse: [{ matcher: 'Edit', hooks: [{ type: 'command', command: '[ ! -f "${CLAUDE_PROJECT_DIR}/.claude/skills/platypus/scripts/platypus" ] || "${CLAUDE_PROJECT_DIR}/.claude/skills/platypus/scripts/platypus" hook' }] }] } }, null, 2) + '\n'), env: env({ PLATYPUS_PROVIDER_ID: 'claude-code' }), files: PLATYPUS_FILES },
  // A harness with a hook surface and no manifest in reach: CONTEXT_STALE
  // carries `hook-not-installed` and the fixed doctor sentence, spelled with
  // the provider's command prefix. The fix names `hooks on` because a project
  // skill folder is there for it to install beside; without one it names
  // `update` (doctor-hook-not-installed-json).
  { id: 'context-hook-not-installed', verb: 'context', workspace: 'ctx-product-only', setup: (ws) => write(ws, '.claude/skills/platypus/SKILL.md', ''), env: env({ PLATYPUS_PROVIDER_ID: 'claude-code' }), files: PLATYPUS_FILES },
  { id: 'context-hook-not-installed-codex', verb: 'context', workspace: 'ctx-product-only', setup: (ws) => write(ws, '.agents/skills/platypus/SKILL.md', ''), env: env({ PLATYPUS_PROVIDER_ID: 'codex' }), files: PLATYPUS_FILES },
  // A declined install prompt keeps it quiet (`hooks off` writes
  // `hook.enabled: false`, covered by context-hook-at-enclosing-git-root-disabled).
  { id: 'context-hook-not-installed-declined', verb: 'context', workspace: 'ctx-product-only', setup: (ws) => write(ws, '.platypus/config.local.json', JSON.stringify({ hook: { consent: 'declined' } }) + '\n'), env: env({ PLATYPUS_PROVIDER_ID: 'claude-code' }), files: PLATYPUS_FILES },
  // A plugin install resolves to the `source` provider, which has no hook
  // surface: the plugin ships its own hooks, so there is nothing to install
  // and no finding.
  { id: 'context-hook-not-installed-plugin', verb: 'context', workspace: 'ctx-product-only', env: env({ PLATYPUS_SKILL_DIR: '<REPO>/plugin/skills/platypus' }), files: PLATYPUS_FILES },
  // A plugin or app-bundled hook leaves no manifest, only its sessions in
  // `.platypus/hook.cache.json`. One updated this week counts as installed:
  // no `hook-not-installed`, no MANUAL_DETECTOR_REQUIRED (#1392). An older one
  // does not. No `files`: the cache carries the setup's clock.
  { id: 'context-hook-recent-cache-codex', verb: 'context', workspace: 'ctx-product-only', setup: (ws) => { write(ws, '.agents/skills/platypus/SKILL.md', ''); hookCache(ws, Date.now()); }, env: env({ PLATYPUS_PROVIDER_ID: 'codex' }) },
  { id: 'context-hook-expired-cache-codex', verb: 'context', workspace: 'ctx-product-only', setup: (ws) => { write(ws, '.agents/skills/platypus/SKILL.md', ''); hookCache(ws, Date.now() - 8 * 24 * 60 * 60 * 1000); }, env: env({ PLATYPUS_PROVIDER_ID: 'codex' }) },
  { id: 'context-hook-recent-cache-plugin', verb: 'context', workspace: 'ctx-product-only', setup: (ws) => hookCache(ws, Date.now()), env: env({ PLATYPUS_SKILL_DIR: '<REPO>/plugin/skills/platypus' }) },

  // ======================================================================
  // doctor
  // ======================================================================
  { id: 'doctor-help', verb: 'doctor', workspace: 'ctx-empty', args: ['--help'], env: env() },
  { id: 'doctor-help-short', verb: 'doctor', workspace: 'ctx-empty', args: ['-h', '--json'], env: env() },
  { id: 'doctor-empty-text', verb: 'doctor', workspace: 'ctx-empty', env: env() },
  { id: 'doctor-empty-json', verb: 'doctor', workspace: 'ctx-empty', args: ['--json'], env: env() },
  { id: 'doctor-impl-only-text', verb: 'doctor', workspace: 'ctx-impl-only', env: env() },
  { id: 'doctor-impl-only-json', verb: 'doctor', workspace: 'ctx-impl-only', args: ['--json'], env: env() },
  { id: 'doctor-system-only-text', verb: 'doctor', workspace: 'ctx-product-only', env: env() },
  { id: 'doctor-system-only-json', verb: 'doctor', workspace: 'ctx-product-only', args: ['--json'], env: env() },
  { id: 'doctor-full-text', verb: 'doctor', workspace: 'ctx-full', setup: sidecarNewer, env: env() },
  { id: 'doctor-full-json', verb: 'doctor', workspace: 'ctx-full', setup: sidecarNewer, args: ['--json'], env: env() },
  {
    id: 'doctor-order-boot-and-deep', verb: 'doctor', workspace: 'ctx-empty',
    setup: (ws) => {
      write(ws, 'SYSTEM.md', '# System\n\n## Scale\n\n10k rps\n');
      write(ws, 'ARCHITECTURE.md', '---\ntopology: monolith\n---\n\n# Architecture: Example\n');
      write(ws, '.platypus/architecture.json', JSON.stringify({ schemaVersion: 1 }));
      write(ws, '.platypus/config.json', JSON.stringify({ unknownSetting: true }));
    },
    args: ['--json'], env: env(),
  },
  { id: 'doctor-full-sidecar-stale', verb: 'doctor', workspace: 'ctx-full', setup: (ws) => { touch(path.join(ws, 'ARCHITECTURE.md'), T_NEW); touch(path.join(ws, '.platypus/architecture.json'), T_OLD); }, args: ['--json'], env: env() },
  { id: 'doctor-monorepo-text', verb: 'doctor', workspace: 'ctx-monorepo', env: env() },
  { id: 'doctor-monorepo-json', verb: 'doctor', workspace: 'ctx-monorepo', args: ['--json'], env: env() },
  { id: 'doctor-monorepo-target-a', verb: 'doctor', workspace: 'ctx-monorepo', args: ['--json', '--target', 'apps/a'], env: env() },
  { id: 'doctor-monorepo-target-b', verb: 'doctor', workspace: 'ctx-monorepo', args: ['--target', 'apps/b/src/worker.ts'], env: env() },
  { id: 'doctor-monorepo-child-cwd', verb: 'doctor', workspace: 'ctx-monorepo', cwd: 'apps/a', args: ['--json'], env: env() },
  { id: 'doctor-monorepo-roots-match-nothing', verb: 'doctor', workspace: 'ctx-monorepo', setup: (ws) => write(ws, '.platypus/config.json', JSON.stringify({ projectRoots: ['services/*'] }, null, 2) + '\n'), env: env() },
  { id: 'doctor-legacy-text', verb: 'doctor', workspace: 'ctx-legacy', setup: legacySetup, env: env(), files: PLATYPUS_FILES },
  { id: 'doctor-legacy-json', verb: 'doctor', workspace: 'ctx-legacy', setup: legacySetup, args: ['--json'], env: env(), files: PLATYPUS_FILES },
  // A Cursor manifest still on the retired preToolUse gate is an `auto`
  // finding; --fix moves the entry to postToolUse in place.
  { id: 'doctor-cursor-gate-json', verb: 'doctor', workspace: 'ctx-product-only', setup: cursorGateSetup, args: ['--json'], env: env({ PLATYPUS_PROVIDER_ID: 'cursor' }), files: ['.cursor/hooks.json'] },
  { id: 'doctor-cursor-gate-fix', verb: 'doctor', workspace: 'ctx-product-only', setup: cursorGateSetup, args: ['--fix'], env: env({ PLATYPUS_PROVIDER_ID: 'cursor' }), files: ['.cursor/hooks.json'] },
  { id: 'doctor-legacy-fix', verb: 'doctor', workspace: 'ctx-legacy', setup: legacySetup, args: ['--fix'], env: env(), files: PLATYPUS_FILES },
  { id: 'doctor-legacy-fix-json', verb: 'doctor', workspace: 'ctx-legacy', setup: legacySetup, args: ['--fix', '--json'], env: env(), files: PLATYPUS_FILES },
  { id: 'doctor-legacy-fix-twice', verb: 'doctor', workspace: 'ctx-legacy', setup: legacySetup, args: ['--fix'], env: env(), files: PLATYPUS_FILES, steps: [{}, {}, { args: ['--json'] }] },
  {
    id: 'doctor-legacy-fix-no-overwrite', verb: 'doctor', workspace: 'ctx-legacy',
    setup: (ws) => { legacySetup(ws); write(ws, '.platypus/architecture.json', JSON.stringify({ schemaVersion: 1 }) + '\n'); },
    args: ['--fix'], env: env(), files: PLATYPUS_FILES,
  },
  {
    // Unstamped SYSTEM.md that already has a canonical section: --fix stamps it.
    id: 'doctor-fix-stamps-system', verb: 'doctor', workspace: 'ctx-product-only',
    setup: (ws) => write(ws, 'SYSTEM.md', '# Unstamped\n\n## Topology\n\nmodular-monolith\n\n## Stack\nHas a canonical section but no stamp.\n'),
    args: ['--fix'], env: env(), files: PLATYPUS_FILES, steps: [{}, {}],
  },
  { id: 'doctor-fix-clean', verb: 'doctor', workspace: 'ctx-full', setup: sidecarNewer, args: ['--fix'], env: env(), files: PLATYPUS_FILES },
  { id: 'doctor-target-missing-value', verb: 'doctor', workspace: 'ctx-full', setup: sidecarNewer, args: ['--json', '--target'], env: env() },
  { id: 'doctor-target-eq-empty', verb: 'doctor', workspace: 'ctx-full', setup: sidecarNewer, args: ['--target='], env: env() },
  { id: 'doctor-target-file', verb: 'doctor', workspace: 'ctx-full', setup: sidecarNewer, args: ['--target=src/routes/orders.ts'], env: env() },
  { id: 'doctor-hook-conflict', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => { write(ws, '.platypus/config.json', JSON.stringify({ hook: { enabled: false } }, null, 2) + '\n'); write(ws, '.claude/settings.local.json', JSON.stringify({ hooks: { PostToolUse: [{ hooks: [{ type: 'command', command: '".claude/skills/platypus/scripts/platypus" hook' }] }] } }, null, 2) + '\n'); }, args: ['--json'], env: env() },
  { id: 'doctor-legacy-live-dir', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => write(ws, '.platypus-live/sessions/s1.json', '{}\n'), args: ['--fix'], env: env() },
  { id: 'doctor-spent-build-artifacts', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => { write(ws, '.platypus/build/state.json', JSON.stringify({ comp: '.platypus/mocks/comp-1.png', finish: { disposition: 'ship', spent: ['.platypus/mocks/comp-2.png', '.platypus/mocks/comp-3.png'] } }) + '\n'); write(ws, '.platypus/mocks/comp-1.png', 'x'); write(ws, '.platypus/mocks/comp-2.png', 'x'); }, args: ['--json'], env: env() },
  { id: 'doctor-architecture-seed-marker', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => write(ws, 'ARCHITECTURE.md', "---\ntopology: modular-monolith\n---\n<!-- SEED: established with the user before implementation; re-run /platypus document once there's code to capture the actual architecture. -->\n# Seed\n\n## Containers & Module Boundaries\nAPI\n"), args: ['--json'], env: env() },
  { id: 'doctor-architecture-coverage-missing-all', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => write(ws, 'ARCHITECTURE.md', '# Thin\n\nNo canonical sections at all.\n'), env: env() },
  { id: 'doctor-sidecar-schema-missing', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => { write(ws, 'ARCHITECTURE.md', "---\ntopology: modular-monolith\n---\n# A\n\n## Containers & Module Boundaries\nx\n\n## Domain Model & Data Ownership\ny\n\n## API & Event Contracts\nz\n"); write(ws, '.platypus/architecture.json', '{"title":"x"}\n'); sidecarNewer(ws); }, args: ['--json'], env: env() },
  { id: 'doctor-config-local-and-shared', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => { write(ws, '.platypus/config.json', '{"buildPath":"comp","detector":{"ignoreRules":["*","GRADIENT-TEXT"]}}\n'); write(ws, '.platypus/config.local.json', '{"buildPath":"maybe","nope":1}\n'); }, env: env() },
  { id: 'doctor-config-malformed', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => write(ws, '.platypus/config.json', '{not json'), env: env() },
  { id: 'doctor-config-array', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => write(ws, '.platypus/config.json', '[1,2]\n'), env: env() },
  { id: 'doctor-hook-script-missing', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => write(ws, '.claude/settings.json', JSON.stringify({ hooks: { Stop: [{ hooks: [{ type: 'command', command: '"${CLAUDE_PROJECT_DIR}/.claude/skills/platypus/scripts/platypus" hook' }] }] } }, null, 2) + '\n'), args: ['--json'], env: env() },
  { id: 'doctor-codex-user-hook-script-missing', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => codexUserHook(ws, '.oracle-home/.codex'), args: ['--json'], env: env({ PLATYPUS_PROVIDER_ID: 'codex' }) },
  { id: 'doctor-codex-home-hook-script-missing', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => codexUserHook(ws, 'codex-home'), args: ['--json'], env: env({ PLATYPUS_PROVIDER_ID: 'codex', CODEX_HOME: `${WS}/codex-home` }) },
  { id: 'doctor-hook-script-present', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => { write(ws, '.claude/settings.json', JSON.stringify({ hooks: { Stop: [{ hooks: [{ type: 'command', command: '".claude/skills/platypus/scripts/platypus" hook' }] }] } }, null, 2) + '\n'); write(ws, '.claude/skills/platypus/scripts/platypus', '#!/bin/sh\n'); }, args: ['--json'], env: env() },
  { id: 'doctor-hook-not-installed-text', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => write(ws, '.claude/skills/platypus/SKILL.md', ''), env: env({ PLATYPUS_PROVIDER_ID: 'claude-code' }) },
  // The skill folder sits above cwd: `hooks on` only installs beside a skill
  // folder in the directory it runs in, so the fix names that directory.
  { id: 'doctor-hook-not-installed-skill-above-cwd', verb: 'doctor', workspace: 'ctx-product-only', cwd: 'web', setup: (ws) => { gitBoundary(ws, '.'); write(ws, '.claude/skills/platypus/SKILL.md', ''); write(ws, 'web/package.json', JSON.stringify({ name: 'web' }) + '\n'); }, args: ['--json'], env: env({ PLATYPUS_PROVIDER_ID: 'claude-code' }) },
  { id: 'doctor-hook-not-installed-json', verb: 'doctor', workspace: 'ctx-product-only', args: ['--json'], env: env({ PLATYPUS_PROVIDER_ID: 'cursor' }) },
  { id: 'doctor-hook-recent-cache-json', verb: 'doctor', workspace: 'ctx-product-only', setup: (ws) => hookCache(ws, Date.now()), args: ['--json'], env: env({ PLATYPUS_PROVIDER_ID: 'cursor' }) },
  {
    id: 'doctor-architecture-drift', verb: 'doctor', workspace: 'ctx-signals',
    setup: (ws) => {
      write(ws, 'src/routes/orders.ts', 'export const ok = true;\n');
      write(ws, 'ARCHITECTURE.md', "---\ntopology: microservices\napi:\n  style: soap\nlayers:\n  order:\n    - routes\n    - missing_layer\n---\n# A\n\nHandlers: `src/routes/gone.ts`.\n\n## Containers & Module Boundaries\nx\n\n## Domain Model & Data Ownership\ny\n\n## API & Event Contracts\nz\n");
    },
    args: ['--json'], env: env(),
  },
  {
    // Package names, HTTP methods, patterns and formats are not files; missing file still flags.
    id: 'doctor-architecture-dead-path-names', verb: 'doctor', workspace: 'ctx-signals',
    setup: (ws) => write(ws, 'ARCHITECTURE.md', '---\ntopology: monolith\n---\n# A\n\nDeps: `@fastify/cors`, `zod/v4`. Routes: `GET /v1/orders`, `api/users/{id}`. Missing: `src/routes/gone.ts`.\n'),
    args: ['--json'], env: env(),
  },
  // `architecture-compact`: proposes a long ARCHITECTURE.md as its map and writes only with --write.
  ...(() => {
    const LONG = '---\ntopology: monolith\n# Mirror of deployment layout.\napi:\n  style: rest   # json\n  errorEnvelope: rfc9457\n---\n\n# Oracle Architecture\n\n**Strict Boundary.** Handlers never query DB tables directly.\n\n## Containers & Module Boundaries\n\n- Keep HTTP handlers thin.\n\n' + 'A long paragraph of architectural history that a map leaves in the archive.\n\n'.repeat(40);
    const long = (ws) => write(ws, 'ARCHITECTURE.md', LONG);
    const files = ['ARCHITECTURE.md', '.platypus/architecture-full.md'];
    return [
      { id: 'architecture-compact-short', verb: 'architecture-compact', workspace: 'ctx-signals', setup: (ws) => write(ws, 'ARCHITECTURE.md', '# A\n\nShort.\n'), env: env(), files },
      { id: 'architecture-compact-propose', verb: 'architecture-compact', workspace: 'ctx-signals', setup: long, env: env(), files },
      { id: 'architecture-compact-write', verb: 'architecture-compact', workspace: 'ctx-signals', setup: long, args: ['--write'], env: env(), files },
      { id: 'architecture-compact-write-archive-link', platforms: ['linux', 'darwin'], verb: 'architecture-compact', workspace: 'ctx-signals', setup: (ws) => { long(ws); fs.mkdirSync(`${ws}/.platypus`, { recursive: true }); fs.symlinkSync(`${ws}/elsewhere.md`, `${ws}/.platypus/architecture-full.md`); }, args: ['--write'], env: env(), files: ['ARCHITECTURE.md', 'elsewhere.md'] },
      { id: 'context-compacted-architecture', verb: 'context', workspace: 'ctx-signals', setup: (ws) => write(ws, 'ARCHITECTURE.md', '---\ntopology: monolith\n---\n\n# Oracle Architecture\n\n<!-- platypus:architecture-map -->\nRules:\n- Strict Boundary. Handlers never query DB tables directly.\nFull: .platypus/architecture-full.md (read a section when you need its detail)\n'), env: env() },
      ...[false, true].flatMap((archived) => {
        const setup = (ws) => {
          write(ws, 'ARCHITECTURE.md', '---\ntopology: monolith\n---\n\n# Oracle Architecture\n\n<!-- platypus:architecture-map -->\nFull: .platypus/architecture-full.md (read a section when you need its detail)\n');
          if (archived) write(ws, '.platypus/architecture-full.md', LONG);
        };
        return (archived ? [true] : [true, false]).map((json) => ({
          id: `doctor-compacted-architecture-${archived ? 'archive' : 'missing'}-${json ? 'json' : 'text'}`,
          verb: 'doctor', workspace: 'ctx-signals', setup, args: json ? ['--json'] : [], env: env(),
        }));
      }),
      { id: 'architecture-compact-write-archive-exists', verb: 'architecture-compact', workspace: 'ctx-signals', setup: (ws) => { long(ws); write(ws, '.platypus/architecture-full.md', 'An earlier original.\n'); }, args: ['--write'], env: env(), files },
    ];
  })(),
  // `architecture-lookup`: one convention, container, contract or section on demand.
  ...(() => {
    const ARCH = '---\ntopology: modular-monolith\napi:\n  style: rest\n---\n\n# Oracle Architecture\n\nSchema: `db/schema.sql`, `db/gone.sql`.\n\n## Containers & Module Boundaries\n\nHTTP routes live in handlers.\n\n## API & Event Contracts\n\nRFC 9457 error envelopes.\n';
    const setup = (ws) => {
      write(ws, 'ARCHITECTURE.md', ARCH);
      write(ws, '.platypus/architecture.json', JSON.stringify({ schemaVersion: 1, containers: [{ name: 'Orders API', runtime: 'node22', purpose: 'Order intake and lift webhooks.' }] }));
    };
    return [
      { id: 'architecture-lookup-token', verb: 'architecture-lookup', workspace: 'ctx-signals', setup, args: ['orders'], env: env() },
      { id: 'architecture-lookup-value-and-section', verb: 'architecture-lookup', workspace: 'ctx-signals', setup, args: ['modular-monolith', 'contracts'], env: env() },
      { id: 'architecture-lookup-nothing', verb: 'architecture-lookup', workspace: 'ctx-signals', setup, args: ['patina'], env: env() },
      { id: 'architecture-lookup-no-term', verb: 'architecture-lookup', workspace: 'ctx-signals', setup, env: env() },
    ];
  })(),
  { id: 'doctor-architecture-no-drift', verb: 'doctor', workspace: 'ctx-signals', setup: (ws) => { write(ws, 'ARCHITECTURE.md', "---\ntopology: monolith\n---\n# A\n\n## Containers & Module Boundaries\nx\n\n## Domain Model & Data Ownership\ny\n\n## API & Event Contracts\nz\n"); gitInit(ws); }, args: ['--json'], env: env() },
  {
    id: 'doctor-coexistence', verb: 'doctor', workspace: 'ctx-full',
    setup: (ws) => {
      sidecarNewer(ws);
      write(ws, 'PRODUCT.md', '# Impeccable Product\n\n## Platform\n\nweb\n');
      write(ws, 'DESIGN.md', '# Impeccable Design\n\n## Colors\n- **Ink** (#111)\n');
    },
    args: ['--json'], env: env(),
  },

  // ======================================================================
  // pin
  // ======================================================================
  { id: 'pin-usage-no-args', verb: 'pin', workspace: 'ctx-pin', env: env() },
  { id: 'pin-usage-one-arg', verb: 'pin', workspace: 'ctx-pin', args: ['pin'], env: env() },
  { id: 'pin-bad-action', verb: 'pin', workspace: 'ctx-pin', args: ['toggle', 'audit'], env: env() },
  { id: 'pin-bad-command', verb: 'pin', workspace: 'ctx-pin', args: ['pin', 'doctor'], env: env() },
  { id: 'pin-bad-command-teach', verb: 'pin', workspace: 'ctx-pin', args: ['pin', 'teach'], env: env() },
  { id: 'pin-no-harness', verb: 'pin', workspace: 'ctx-empty', args: ['pin', 'audit'], env: env(), files: ['.*/skills/**'] },
  { id: 'pin-unpin-no-harness', verb: 'pin', workspace: 'ctx-empty', args: ['unpin', 'audit'], env: env(), files: ['.*/skills/**'] },
  { id: 'pin-polish', verb: 'pin', workspace: 'ctx-pin', args: ['pin', 'polish'], env: env(), files: ['.*/skills/**'] },
  { id: 'pin-audit-skips-existing', verb: 'pin', workspace: 'ctx-pin', args: ['pin', 'audit'], env: env(), files: ['.*/skills/**'] },
  { id: 'pin-critique-from-subdir', verb: 'pin', workspace: 'ctx-pin', cwd: 'sub/deeper', setup: (ws) => fs.mkdirSync(path.join(ws, 'sub/deeper'), { recursive: true }), args: ['pin', 'critique'], env: env(), files: ['.*/skills/**'] },
  // #1696: a .git and package.json in the home dir are not a project, so a
  // pin from a marker-less folder below home never writes into home's harness.
  {
    id: 'pin-git-home-not-project-root', verb: 'pin', workspace: 'ctx-empty', cwd: 'proj/sub',
    setup: (ws) => { fs.mkdirSync(path.join(ws, '.git')); fs.mkdirSync(path.join(ws, 'proj/sub'), { recursive: true }); write(ws, '.claude/skills/platypus/SKILL.md', '---\nname: platypus\n---\n'); },
    args: ['pin', 'polish'], env: env({ HOME: WS, USERPROFILE: WS }), files: ['.*/skills/**'],
  },
  { id: 'pin-unpin-nothing-pinned', verb: 'pin', workspace: 'ctx-pin', args: ['unpin', 'polish'], env: env(), files: ['.*/skills/**'] },
  { id: 'pin-unpin-skips-non-pinned', verb: 'pin', workspace: 'ctx-pin', args: ['unpin', 'audit'], env: env(), files: ['.*/skills/**'] },
  { id: 'pin-then-unpin', verb: 'pin', workspace: 'ctx-pin', env: env(), files: ['.*/skills/**'], steps: [{ args: ['pin', 'critique'] }, { args: ['pin', 'critique'] }, { args: ['unpin', 'critique'] }, { args: ['unpin', 'critique'] }] },
  { id: 'pin-i-platypus-alias', verb: 'pin', workspace: 'ctx-empty', setup: (ws) => write(ws, '.codex/skills/i-platypus/SKILL.md', '---\nname: i-platypus\n---\n'), args: ['pin', 'shape'], env: env(), files: ['.*/skills/**'] },
  // #483: OpenCode does not surface a pinned SKILL.md in its slash menu, so a
  // pin there writes `commands/platypus-<cmd>.md` instead, in the project
  // scope and in the user config dir, and never a `.opencode/skills/<cmd>`.
  {
    id: 'pin-opencode-project', verb: 'pin', workspace: 'ctx-empty',
    setup: (ws) => write(ws, '.opencode/skills/platypus/SKILL.md', '---\nname: platypus\n---\n'),
    args: ['pin', 'polish'], env: env(), files: ['.*/skills/**', '.*/commands/**'],
  },
  {
    id: 'pin-opencode-user-scope', verb: 'pin', workspace: 'ctx-empty',
    args: ['pin', 'polish'],
    env: env({ OPENCODE_CONFIG_DIR: `${WS}/oc-config` }),
    setup: (ws) => write(ws, 'oc-config/skills/platypus/SKILL.md', '---\nname: platypus\n---\n'),
    files: ['oc-config/**'],
  },
  {
    id: 'pin-opencode-skips-foreign-command', verb: 'pin', workspace: 'ctx-empty',
    setup: (ws) => {
      write(ws, '.opencode/skills/platypus/SKILL.md', '---\nname: platypus\n---\n');
      write(ws, '.opencode/commands/platypus-polish.md', '---\ndescription: hand written\n---\n');
    },
    args: ['pin', 'polish'], env: env(), files: ['.*/skills/**', '.*/commands/**'],
  },
  {
    id: 'pin-opencode-then-unpin', verb: 'pin', workspace: 'ctx-empty',
    setup: (ws) => write(ws, '.opencode/skills/platypus/SKILL.md', '---\nname: platypus\n---\n'),
    env: env(), files: ['.*/skills/**', '.*/commands/**'],
    steps: [{ args: ['pin', 'polish'] }, { args: ['unpin', 'polish'] }, { args: ['unpin', 'polish'] }],
  },
  {
    id: 'pin-opencode-unpin-skips-foreign', verb: 'pin', workspace: 'ctx-empty',
    setup: (ws) => write(ws, '.opencode/commands/platypus-polish.md', '---\ndescription: hand written\n---\n'),
    args: ['unpin', 'polish'], env: env(), files: ['.*/skills/**', '.*/commands/**'],
  },

  // ======================================================================
  // service-brief
  // ======================================================================
  { id: 'service-brief-usage', verb: 'service-brief', workspace: 'ctx-full', env: env() },
  { id: 'service-brief-unknown', verb: 'service-brief', workspace: 'ctx-full', args: ['delete', 'x'], env: env() },
  { id: 'service-brief-path-file', verb: 'service-brief', workspace: 'ctx-full', args: ['path', 'src/routes/orders.ts'], env: env() },
  { id: 'service-brief-path-route', verb: 'service-brief', workspace: 'ctx-full', args: ['path', 'route:/docs/intro/'], env: env() },
  { id: 'service-brief-path-slash', verb: 'service-brief', workspace: 'ctx-full', args: ['path', '/'], env: env() },
  { id: 'service-brief-path-url', verb: 'service-brief', workspace: 'ctx-full', args: ['path', 'https://Platypus.Style/docs/audit/?x=1#top'], env: env() },
  { id: 'service-brief-path-outside', verb: 'service-brief', workspace: 'ctx-full', args: ['path', '../elsewhere/x.ts'], env: env() },
  { id: 'service-brief-path-missing-target', verb: 'service-brief', workspace: 'ctx-full', args: ['path'], env: env() },
  { id: 'service-brief-path-from-subdir', verb: 'service-brief', workspace: 'ctx-full', cwd: 'src', args: ['path', 'routes/orders.ts'], env: env() },
  { id: 'service-brief-list', verb: 'service-brief', workspace: 'ctx-full', args: ['list'], env: env() },
  { id: 'service-brief-list-empty', verb: 'service-brief', workspace: 'ctx-empty', args: ['list'], env: env() },
  { id: 'service-brief-read-primary', verb: 'service-brief', workspace: 'ctx-full', args: ['read', 'src/routes/orders.ts'], env: env() },
  { id: 'service-brief-read-related', verb: 'service-brief', workspace: 'ctx-full', args: ['read', 'src/services/billing.ts'], env: env() },
  { id: 'service-brief-read-route', verb: 'service-brief', workspace: 'ctx-full', args: ['read', '/pricing'], env: env() },
  { id: 'service-brief-read-route-prefixed', verb: 'service-brief', workspace: 'ctx-full', args: ['read', 'route:/pricing/'], env: env() },
  { id: 'service-brief-read-not-found', verb: 'service-brief', workspace: 'ctx-full', args: ['read', 'src/routes/about.ts'], env: env() },
  { id: 'service-brief-read-no-target-ambiguous', verb: 'service-brief', workspace: 'ctx-full', args: ['read'], env: env() },
  { id: 'service-brief-read-no-target-only-brief', verb: 'service-brief', workspace: 'ctx-full', setup: (ws) => fs.rmSync(path.join(ws, '.platypus/services/route-pricing.md')), args: ['read'], env: env() },
  { id: 'service-brief-read-none', verb: 'service-brief', workspace: 'ctx-empty', args: ['read', 'src/x.ts'], env: env() },
  { id: 'service-brief-read-invalid-target', verb: 'service-brief', workspace: 'ctx-full', args: ['read', 'route:../etc'], env: env() },
  { id: 'service-brief-read-monorepo-child', verb: 'service-brief', workspace: 'ctx-monorepo', setup: (ws) => write(ws, 'apps/a/.platypus/services/src-server-ts.md', '---\nversion: 1\nslug: "src-server-ts"\nprimary_target: "src/server.ts"\nrelated_targets: []\n---\n\n# Service brief: A\n'), args: ['read', 'apps/a/src/server.ts'], env: env() },
  { id: 'service-brief-read-monorepo-legacy', verb: 'service-brief', workspace: 'ctx-monorepo', cwd: 'apps/a', setup: (ws) => write(ws, 'apps/a/.platypus/services/apps-a-src-server-ts.md', '---\nversion: 1\nslug: "apps-a-src-server-ts"\nprimary_target: "apps/a/src/server.ts"\nrelated_targets: []\n---\n\n# Service brief: A, written from the repo root\n'), args: ['read', 'src/server.ts'], env: env() },
  { id: 'service-brief-read-monorepo-prefix-dir', verb: 'service-brief', workspace: 'ctx-monorepo', cwd: 'apps/a', setup: (ws) => { write(ws, 'apps/a/a/src/server.ts', 'export default 1\n'); write(ws, 'apps/a/.platypus/services/a-src-server-ts.md', '---\nversion: 1\nslug: "a-src-server-ts"\nprimary_target: "a/src/server.ts"\nrelated_targets: []\n---\n\n# Service brief: nested a\n'); }, args: ['read', 'src/server.ts'], env: env() },
  { id: 'service-brief-write-usage', verb: 'service-brief', workspace: 'ctx-full', args: ['write', 'src/routes/about.ts'], env: env() },
  {
    id: 'service-brief-write-read-list', verb: 'service-brief', workspace: 'ctx-full',
    setup: (ws) => write(ws, 'body.md', '# Service brief: About\n\n## Mode\nRead\n\nTell the story.\n\n'),
    env: env(), files: ['.platypus/services/**'],
    steps: [
      { args: ['write', 'src/routes/about.ts', `${WS}/body.md`, 'src/services/team.ts', 'src/routes/about.ts', 'src/services/team.ts'] },
      { args: ['read', 'src/services/team.ts'] },
      { args: ['list'] },
      { args: ['write', 'src/routes/about.ts', `${WS}/body.md`] },
      { args: ['read', 'src/services/team.ts'] },
    ],
  },
  { id: 'service-brief-write-route', platforms: ['linux', 'darwin'], verb: 'service-brief', workspace: 'ctx-empty', setup: (ws) => write(ws, 'body.md', 'Root route brief.'), args: ['write', '/', `${WS}/body.md`, 'route:/home/'], env: env(), files: ['.platypus/services/**'] },
  { id: 'service-brief-write-url', verb: 'service-brief', workspace: 'ctx-empty', setup: (ws) => write(ws, 'body.md', 'URL brief.'), args: ['write', 'https://example.com/pricing/#plans', `${WS}/body.md`], env: env(), files: ['.platypus/services/**'] },
  { id: 'service-brief-write-invalid-target', verb: 'service-brief', workspace: 'ctx-empty', setup: (ws) => write(ws, 'body.md', 'x'), args: ['write', '.', `${WS}/body.md`], env: env(), files: ['.platypus/services/**'] },
  { id: 'service-brief-write-missing-body', verb: 'service-brief', workspace: 'ctx-empty', args: ['write', 'src/x.ts', `${WS}/nope.md`], env: env(), files: ['.platypus/services/**'] },
  { id: 'service-brief-write-monorepo-child', verb: 'service-brief', workspace: 'ctx-monorepo', setup: (ws) => write(ws, 'body.md', 'Child brief.'), args: ['write', 'apps/b/src/worker.ts', `${WS}/body.md`], env: env(), files: ['**/.platypus/services/**'] },

  // ======================================================================
  // critique-storage
  // ======================================================================
  { id: 'critique-usage', verb: 'critique-storage', workspace: 'ctx-full', env: env() },
  { id: 'critique-unknown', verb: 'critique-storage', workspace: 'ctx-full', args: ['delete', 'x'], env: env() },
  { id: 'critique-slug-path', verb: 'critique-storage', workspace: 'ctx-full', args: ['slug', 'src/pages/index.astro'], env: env() },
  { id: 'critique-slug-url', verb: 'critique-storage', workspace: 'ctx-full', args: ['slug', 'http://localhost:3000/pricing'], env: env() },
  { id: 'critique-slug-passthrough', verb: 'critique-storage', workspace: 'ctx-full', args: ['slug', 'already-a-slug'], env: env() },
  { id: 'critique-slug-dot', verb: 'critique-storage', workspace: 'ctx-full', args: ['slug', '.'], env: env() },
  { id: 'critique-slug-empty', verb: 'critique-storage', workspace: 'ctx-full', args: ['slug', '   '], env: env() },
  { id: 'critique-slug-missing', verb: 'critique-storage', workspace: 'ctx-full', args: ['slug'], env: env() },
  { id: 'critique-slug-long', verb: 'critique-storage', workspace: 'ctx-full', args: ['slug', 'src/very/deeply/nested/directory/structure/with/many/segments/component-name.tsx'], env: env() },
  { id: 'critique-slug-outside', verb: 'critique-storage', workspace: 'ctx-full', args: ['slug', '../other/Page.tsx'], env: env() },
  { id: 'critique-latest-none', verb: 'critique-storage', workspace: 'ctx-empty', args: ['latest', 'src/x.tsx'], env: env() },
  { id: 'critique-latest-existing', verb: 'critique-storage', workspace: 'ctx-full', args: ['latest', 'src/pages/index.astro'], env: env() },
  { id: 'critique-latest-other-slug', verb: 'critique-storage', workspace: 'ctx-full', args: ['latest', 'route-pricing'], env: env() },
  { id: 'critique-trend-existing', verb: 'critique-storage', workspace: 'ctx-full', args: ['trend', 'src-pages-index-astro'], env: env() },
  { id: 'critique-trend-none', verb: 'critique-storage', workspace: 'ctx-full', args: ['trend', 'nothing-here', '3'], env: env() },
  { id: 'critique-write-usage', verb: 'critique-storage', workspace: 'ctx-full', args: ['write', 'src/pages/index.astro'], env: env() },
  { id: 'audit-storage-usage', verb: 'audit-storage', workspace: 'ctx-full', args: ['trend', 'x'], env: env() },
  {
    // #1329: reports.enabled false writes nothing and says so.
    id: 'report-write-reports-off', verb: 'audit-storage', workspace: 'ctx-empty',
    setup: (ws) => { write(ws, '.platypus/config.json', '{"reports":{"enabled":false}}'); write(ws, 'body.md', '# Audit\n'); },
    args: ['write', 'src/App.tsx', `${WS}/body.md`], env: env(),
  },
  {
    // The snapshot filename carries the wall clock, so files are not
    // snapshotted; latest/trend afterwards prove the round trip. The written
    // path is masked by normalize() (see lib.mjs, critique stamps).
    id: 'critique-write-then-read', verb: 'critique-storage', workspace: 'ctx-empty',
    setup: (ws) => { write(ws, 'body.md', '# Critique\n\nScore 81/100.\n\n'); write(ws, 'body2.md', 'Second pass.\n'); },
    env: env({ PLATYPUS_CRITIQUE_META: JSON.stringify({ total_score: 81, p0_count: 0, p1_count: 2, target: 'src/App.tsx', note: 'ratio 3:1 #hero', slug: 'ignored', timestamp: 'ignored' }) }),
    steps: [
      { args: ['write', 'src/App.tsx', `${WS}/body.md`] },
      { args: ['latest', 'src/App.tsx'] },
      { args: ['write', 'src-app-tsx', `${WS}/body2.md`], env: env({ PLATYPUS_CRITIQUE_META: '{not json' }) },
      { args: ['latest', 'src-app-tsx'] },
      { args: ['trend', 'src/App.tsx'] },
      { args: ['trend', 'src/App.tsx', '1'] },
    ],
  },
  { id: 'critique-write-monorepo-child', verb: 'critique-storage', workspace: 'ctx-monorepo', cwd: 'apps/a', setup: (ws) => write(ws, 'body.md', 'Child critique.\n'), args: ['write', 'src/App.tsx', `${WS}/body.md`], env: env(), steps: [{}, { args: ['latest', 'src/App.tsx'] }, { args: ['latest', 'src/App.tsx'], cwd: 'apps/b' }] },

  // ======================================================================
  // context-signals
  // ======================================================================
  { id: 'signals-empty', verb: 'context-signals', workspace: 'ctx-empty', env: env() },
  { id: 'signals-impl-only', verb: 'context-signals', workspace: 'ctx-impl-only', env: env() },
  { id: 'signals-full-with-critique', verb: 'context-signals', workspace: 'ctx-full', setup: sidecarNewer, env: env() },
  { id: 'signals-critique-legacy-keys', verb: 'context-signals', workspace: 'ctx-empty', setup: (ws) => write(ws, '.platypus/critique/2026-02-02T02-02-02Z__x.md', '---\nscore: "88"\np0: 0\np1: 2\ntimestamp: "2026-02-02T02:02:02.000Z"\nslug: x\n---\nbody\n'), env: env() },
  { id: 'signals-critique-blank-keys', verb: 'context-signals', workspace: 'ctx-empty', setup: (ws) => write(ws, '.platypus/critique/2026-02-02T02-02-02Z__x.md', '---\ntotal_score: n/a\nslug: x\n---\nbody\n'), env: env() },
  { id: 'signals-git-clean-main', verb: 'context-signals', workspace: 'ctx-signals', setup: gitInit, env: env() },
  { id: 'signals-git-dirty-main', verb: 'context-signals', workspace: 'ctx-signals', setup: gitDirty, env: env() },
  { id: 'signals-git-feature-branch', verb: 'context-signals', workspace: 'ctx-signals', setup: gitFeature, env: env() },
  { id: 'signals-git-dirty-non-backend', verb: 'context-signals', workspace: 'ctx-signals', setup: (ws) => { gitInit(ws); write(ws, 'dist/bundle.ts', 'export const x = 2;\n'); write(ws, 'README.md', 'x\n'); write(ws, 'src/Card.tsx', 'export const Card = () => null;\n'); }, env: env() },
  { id: 'signals-git-dirty-renamed', verb: 'context-signals', workspace: 'ctx-signals', setup: (ws) => { gitInit(ws); git(ws, 'mv', 'src/index.ts', 'src/server.ts'); }, env: env() },

  // ======================================================================
  // serve-question (no browser, no listening server)
  // ======================================================================
  { id: 'question-schema', verb: 'serve-question', workspace: 'ctx-empty', args: ['--schema'], env: env() },
  { id: 'question-disabled', verb: 'serve-question', workspace: 'ctx-empty', args: ['--schema'], env: env({ PLATYPUS_QUESTION_DISABLED: '1' }) },
  { id: 'question-headless-ci', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => write(ws, 'payload.json', JSON.stringify(QUESTION_PAYLOAD)), args: ['--payload', 'payload.json'], env: env({ CI: '1' }) },
  { id: 'question-headless-ci-start', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => write(ws, 'payload.json', JSON.stringify(QUESTION_PAYLOAD)), args: ['--start', '--payload', 'payload.json'], env: env({ CI: '1' }) },
  { id: 'question-headless-agent-start', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => write(ws, 'payload.json', JSON.stringify(QUESTION_PAYLOAD)), args: ['--start', '--payload', 'payload.json'], env: env({ CLAUDE_CODE_ENTRYPOINT: 'sdk-cli' }) },
  { id: 'question-wait-no-key', verb: 'serve-question', workspace: 'ctx-empty', args: ['--wait'], env: env() },
  { id: 'question-wait-no-server', verb: 'serve-question', workspace: 'ctx-empty', args: ['--wait', '--key', 'k1', '--poll', '2'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-wait-answer-ready', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, '.platypus/questions/k1.answer.json', JSON.stringify({ optionId: 'a', steer: 'keep the type', hero: 'https://x/hero.webp', comp: '.platypus/mocks/decision/a.webp', buildPath: 'comp', buildPathFlipped: false })); }, args: ['--wait', '--key', 'k1', '--poll', '2'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-wait-answer-reroll', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, '.platypus/questions/k1.answer.json', JSON.stringify({ optionId: 'reroll', steer: '', register: 'bolder' })); }, args: ['--wait', '--key', 'k1', '--poll', '2'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-wait-answer-canon-followup', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, '.platypus/questions/k1.answer.json', JSON.stringify({ optionId: 'canon', steer: '', followup: true, buildPath: 'code', buildPathFlipped: true })); }, args: ['--wait', '--key', 'k1', '--poll', '2'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-wait-answer-raw', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, '.platypus/questions/k1.answer.json', 'not-json'); }, args: ['--wait', '--key', 'k1', '--poll', '2'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-wait-flip', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, '.platypus/questions/k1.flip.json', JSON.stringify({ buildPath: 'comp' })); }, args: ['--wait', '--key', 'k1', '--poll', '2'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-wait-page-closed', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/', lastBeat: 1000 })), args: ['--wait', '--key', 'k1', '--poll', '2'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-wait-hidden-tab-beat', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/', lastBeat: Date.now() - 30000 })), args: ['--wait', '--key', 'k1', '--poll', '2'], env: env() },
  // #1566: one hand unanswered past 30 minutes stops asking for reruns (exit 5); a younger hand still waits (exit 3).
  { id: 'question-wait-pending-budget', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/', lastBeat: Date.now() })); write(ws, '.platypus/questions/k1.hand.json', JSON.stringify({ digest: '0000000000000000', comps: [], pre: {}, startedAt: Date.now() - 31 * 60 * 1000 })); }, args: ['--wait', '--key', 'k1', '--poll', '0'], env: env() },
  { id: 'question-wait-within-budget', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/', lastBeat: Date.now() })); write(ws, '.platypus/questions/k1.hand.json', JSON.stringify({ digest: '0000000000000000', comps: [], pre: {}, startedAt: Date.now() - 29 * 60 * 1000 })); }, args: ['--wait', '--key', 'k1', '--poll', '0'], env: env() },
  // A server restarted on the same hand (the server-gone path) restarts the clock.
  { id: 'question-wait-restarted-server-budget', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/', lastBeat: Date.now(), startedAt: Date.now() - 60 * 1000 })); write(ws, '.platypus/questions/k1.hand.json', JSON.stringify({ digest: '0000000000000000', comps: [], pre: {}, startedAt: Date.now() - 31 * 60 * 1000 })); }, args: ['--wait', '--key', 'k1', '--poll', '0'], env: env() },
  // A re-roll (fresh hand) on a server past the budget restarts the clock too.
  { id: 'question-wait-rerolled-hand-budget', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/', lastBeat: Date.now(), startedAt: Date.now() - 31 * 60 * 1000 })); write(ws, '.platypus/questions/k1.hand.json', JSON.stringify({ digest: '0000000000000000', comps: [], pre: {}, startedAt: Date.now() - 60 * 1000 })); }, args: ['--wait', '--key', 'k1', '--poll', '0'], env: env() },
  // --start ran in proj/ and recorded that root under the (isolated) home, so --wait from the workspace root still reaches the live round.
  { id: 'question-wait-recorded-root', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, 'proj/.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, '.oracle-home/.platypus/questions/k1.root.json', JSON.stringify({ root: path.join(ws, 'proj') })); }, args: ['--wait', '--key', 'k1', '--poll', '2'], env: env() },
  { id: 'question-stop-recorded-root', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, 'proj/.platypus/questions/k1.state.json', JSON.stringify({ pid: 2147483000, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, '.oracle-home/.platypus/questions/k1.root.json', JSON.stringify({ root: path.join(ws, 'proj') })); }, args: ['--stop', '--key', 'k1'], env: env(), files: ['proj/.platypus/questions/**', '.oracle-home/.platypus/questions/**'] },
  // The payload is read from the calling directory, the next round lands under the recorded root.
  { id: 'question-update-recorded-root', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, 'proj/.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, '.oracle-home/.platypus/questions/k1.root.json', JSON.stringify({ root: path.join(ws, 'proj') })); write(ws, 'payload.json', JSON.stringify(QUESTION_PAYLOAD)); }, args: ['--update', '--key', 'k1', '--payload', 'payload.json'], env: env(), files: ['proj/.platypus/questions/k1.next.json'] },
  // A comp-round pick collected from another directory still reads the recorded root's build state: APPROVED COMP, not CHOSEN COMP.
  { id: 'question-wait-answer-decision-comp-recorded-root', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, 'proj/.platypus/build/state.json', JSON.stringify({ phase: 'comps', decisionComp: '.platypus/mocks/decision/a.png' })); write(ws, 'proj/.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/', comps: ['.platypus/mocks/decision/a.png', '.platypus/mocks/comp-2.png'] })); write(ws, 'proj/.platypus/mocks/decision/a.png', 'png'); write(ws, 'proj/.platypus/mocks/decision/a.png.json', JSON.stringify({ prompt: 'a' })); write(ws, 'proj/.platypus/mocks/comp-2.png', 'png'); write(ws, 'proj/.platypus/mocks/comp-2.png.json', JSON.stringify({ prompt: 'b' })); write(ws, 'proj/.platypus/questions/k1.answer.json', JSON.stringify({ optionId: 'one', steer: '', comp: '.platypus/mocks/decision/a.png' })); write(ws, '.oracle-home/.platypus/questions/k1.root.json', JSON.stringify({ root: path.join(ws, 'proj') })); }, args: ['--wait', '--key', 'k1', '--poll', '2'], env: env() },
  // --stop of a round in cwd leaves a pointer that names another project's round of the same key.
  { id: 'question-stop-keeps-other-root', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: 2147483000, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, '.oracle-home/.platypus/questions/k1.root.json', JSON.stringify({ root: path.join(ws, 'proj') })); }, args: ['--stop', '--key', 'k1'], env: env(), files: ['.oracle-home/.platypus/questions/**'] },
  { id: 'question-wait-dead-pid', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: 2147483000, port: 1, url: 'http://127.0.0.1:1/', lastBeat: 1000 })), args: ['--wait', '--key', 'k1', '--poll', '2'], env: env(), files: ['.platypus/questions/**'] },
  // The decision-comp backstop: comps the live round declared (state.comps) that landed without a <comp>.json sidecar are named on every --wait return; b has its sidecar and c has not landed, so only a is named.
  { id: 'question-wait-comp-sidecar-missing', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/', comps: ['.platypus/mocks/decision/a.png', '.platypus/mocks/decision/b.png', '.platypus/mocks/decision/c.png'] })); write(ws, '.platypus/mocks/decision/a.png', 'png'); write(ws, '.platypus/mocks/decision/b.png', 'png'); write(ws, '.platypus/mocks/decision/b.png.json', JSON.stringify({ prompt: 'b' })); }, args: ['--wait', '--key', 'k1', '--poll', '0'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-wait-answer-comp-sidecar-missing', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/', comps: ['.platypus/mocks/decision/a.png', '.platypus/mocks/decision/b.png'] })); write(ws, '.platypus/mocks/decision/a.png', 'png'); write(ws, '.platypus/mocks/decision/b.png', 'png'); write(ws, '.platypus/questions/k1.answer.json', JSON.stringify({ optionId: 'a', steer: '', comp: '.platypus/mocks/decision/a.png', buildPath: 'comp', buildPathFlipped: false })); }, args: ['--wait', '--key', 'k1', '--poll', '2'], env: env(), files: ['.platypus/questions/**'] },
  // Provenance: a declared comp counts for the hand only when its bytes differ from the file that sat at the slot when the hand began (the hand file's `pre` fingerprints). a is still those bytes (sha256 of "png"), so it is named COMP STALE, not a missing sidecar; b never landed.
  { id: 'question-wait-comp-stale', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/', comps: ['.platypus/mocks/decision/a.png', '.platypus/mocks/decision/b.png'] })); write(ws, '.platypus/questions/k1.hand.json', JSON.stringify({ digest: '0000000000000000', comps: ['.platypus/mocks/decision/a.png', '.platypus/mocks/decision/b.png'], pre: { '.platypus/mocks/decision/a.png': '8f8cbb7dcf46e0bc7d53265749a6c17d116093a6ba95e442764060c76fd4a86c' } })); write(ws, '.platypus/mocks/decision/a.png', 'png'); }, args: ['--wait', '--key', 'k1', '--poll', '0'], env: env(), files: ['.platypus/questions/**'] },
  // The render-check NEXT line prints once per hand: k1.render-check already holds this hand's id, so a later poll with a landed, sidecar-carrying decision comp stays quiet.
  { id: 'question-wait-render-check-once', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/', comps: ['.platypus/mocks/decision/a.png'] })); write(ws, '.platypus/questions/k1.hand.json', JSON.stringify({ id: 'h1', digest: '0000000000000000', comps: ['.platypus/mocks/decision/a.png'], pre: {} })); write(ws, '.platypus/questions/k1.render-check', 'h1'); write(ws, '.platypus/mocks/decision/a.png', 'png'); write(ws, '.platypus/mocks/decision/a.png.json', JSON.stringify({ prompt: 'a' })); }, args: ['--wait', '--key', 'k1', '--poll', '0'], env: env(), files: ['.platypus/questions/**'] },
  // --update with a round that declares comps prints the NEXT visualize.md line; a code-led round (comp slots as flip reserve) does not.
  { id: 'question-update-comps-next', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, 'payload.json', JSON.stringify({ title: 'Pick', options: [{ id: 'a', kind: 'assigned', label: 'A', thesis: 'One.', comp: '.platypus/mocks/decision/a.png' }, { id: 'b', kind: 'dealt', label: 'B', thesis: 'Two.', comp: '.platypus/mocks/decision/b.png' }], buildPath: { value: 'comp', toggle: true } })); }, args: ['--update', '--key', 'k1', '--payload', 'payload.json'], env: env(), files: ['.platypus/questions/*.hand.json'],
    // The per-hand id mixes the clock and the pid, so it is masked.
    normalize: [['("id":")[0-9a-f]{16}', 'g', '$1<HAND_ID>']] },
  // Every card on a direction or surface page declares kind, and a challenger its catalogId among the dealt worlds: --update refuses the payload until it does.
  { id: 'question-update-card-identity-missing', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, 'payload.json', JSON.stringify({ title: 'Pick', options: [{ id: 'a', label: 'A', thesis: 'One.' }, { id: 'c', kind: 'challenger', catalogId: 'nope', label: 'C', thesis: 'Two.' }], buildPath: { value: 'code', toggle: true } })); }, args: ['--update', '--key', 'k1', '--payload', 'payload.json'], env: env() },
  { id: 'question-update-code-led-no-next', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, 'payload.json', JSON.stringify({ title: 'Pick', options: [{ id: 'a', kind: 'assigned', label: 'A', thesis: 'One.', comp: '.platypus/mocks/decision/a.png' }], buildPath: { value: 'code', toggle: true } })); }, args: ['--update', '--key', 'k1', '--payload', 'payload.json'], env: env() },
  // A comp-round payload serves comps that already exist, so --update prints no NEXT line.
  { id: 'question-update-comps-landed-no-next', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, '.platypus/mocks/comp-a.png', 'png'); write(ws, '.platypus/mocks/comp-b.png', 'png'); write(ws, 'payload.json', JSON.stringify({ title: 'Pick', options: [{ id: 'a', label: 'A', thesis: 'One.', comp: '.platypus/mocks/comp-a.png' }, { id: 'b', label: 'B', thesis: 'Two.', comp: '.platypus/mocks/comp-b.png' }] })); }, args: ['--update', '--key', 'k1', '--payload', 'payload.json'], env: env() },
  // Card images already in the workspace are named by path and never fetched again; the one that is not there keeps its URL, and the line says what to do with it.
  {
    id: 'question-update-world-cards-in-workspace', verb: 'serve-question', workspace: 'ctx-product-only', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, 'payload.json', JSON.stringify(DIRECTION_WITH_COMPS)); write(ws, '.platypus/questions/roll.json', JSON.stringify({ scope: 'direction', key: 'k', reroll: 0, at: Date.now(), worlds: WORLDS })); for (const f of ['fixture-press-board.webp', 'fixture-press-hero.webp', 'fixture-signal-board.png']) write(ws, `.platypus/mocks/worlds/${f}`, 'card'); }, args: ['--update', '--key', 'k1', '--payload', 'payload.json'], env: env({ PLATYPUS_IMAGE_GEN_FAKE: '1' }), files: ['.platypus/questions/roll.json', '.platypus/mocks/worlds/**'] },
  // A roll record past its hour, and a surface roll (its challengers change topology under a committed identity), hand over no card: the NEXT line is the plain one.
  { id: 'question-update-world-cards-expired', verb: 'serve-question', workspace: 'ctx-product-only', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, 'payload.json', JSON.stringify(DIRECTION_WITH_COMPS)); write(ws, '.platypus/questions/roll.json', JSON.stringify({ scope: 'direction', key: 'k', reroll: 0, at: 1000, worlds: WORLDS })); }, args: ['--update', '--key', 'k1', '--payload', 'payload.json'], env: env({ PLATYPUS_IMAGE_GEN_FAKE: '1' }), files: ['.platypus/mocks/worlds/**'] },
  { id: 'question-update-world-cards-surface-roll', verb: 'serve-question', workspace: 'ctx-product-only', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, 'payload.json', JSON.stringify({ ...SURFACE_NO_COMPS, options: SURFACE_NO_COMPS.options.map((o) => ({ ...o, comp: `.platypus/mocks/decision/${o.id}.png` })) })); write(ws, '.platypus/questions/roll.json', JSON.stringify({ scope: 'surface', key: 'k', reroll: 0, at: Date.now(), worlds: WORLDS })); }, args: ['--update', '--key', 'k1', '--payload', 'payload.json'], env: env({ PLATYPUS_IMAGE_GEN_FAKE: '1' }), files: ['.platypus/mocks/worlds/**'] },
  // A comp-round pick (comp directly under .platypus/mocks/) is the approved comp, not decision option one.
  { id: 'question-wait-answer-comp-round', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/', comps: ['.platypus/mocks/comp-b-open-book.png'] })); write(ws, '.platypus/mocks/comp-b-open-book.png', 'png'); write(ws, '.platypus/mocks/comp-b-open-book.png.json', JSON.stringify({ prompt: 'b' })); write(ws, '.platypus/questions/k1.answer.json', JSON.stringify({ optionId: 'b', steer: '', comp: '.platypus/mocks/comp-b-open-book.png' })); }, args: ['--wait', '--key', 'k1', '--poll', '2'], env: env(), files: ['.platypus/questions/**'] },
  // In the comp round, a pick of the decision comp build-phase recorded as option one is the approval too.
  { id: 'question-wait-answer-decision-comp-in-round', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/build/state.json', JSON.stringify({ phase: 'comps', decisionComp: '.platypus/mocks/decision/a.png' })); write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/', comps: ['.platypus/mocks/decision/a.png', '.platypus/mocks/comp-2.png'] })); write(ws, '.platypus/mocks/decision/a.png', 'png'); write(ws, '.platypus/mocks/decision/a.png.json', JSON.stringify({ prompt: 'a' })); write(ws, '.platypus/mocks/comp-2.png', 'png'); write(ws, '.platypus/mocks/comp-2.png.json', JSON.stringify({ prompt: 'b' })); write(ws, '.platypus/questions/k1.answer.json', JSON.stringify({ optionId: 'one', steer: '', comp: '.platypus/mocks/decision/a.png' })); }, args: ['--wait', '--key', 'k1', '--poll', '2'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-stop-no-key', verb: 'serve-question', workspace: 'ctx-empty', args: ['--stop'], env: env() },
  { id: 'question-stop-nothing', verb: 'serve-question', workspace: 'ctx-empty', args: ['--stop', '--key', 'k1'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-stop-clears-files', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: 2147483000, port: 1, url: 'x' })); write(ws, '.platypus/questions/k1.answer.json', '{}'); write(ws, '.platypus/questions/k1.log', 'log\n'); }, args: ['--stop', '--key', 'k1'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-update-no-key', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => write(ws, 'payload.json', JSON.stringify(QUESTION_PAYLOAD)), args: ['--update', '--payload', 'payload.json'], env: env() },
  { id: 'question-update-empty-options', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => write(ws, 'payload.json', JSON.stringify({ options: [] })), args: ['--update', '--key', 'k1', '--payload', 'payload.json'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-update-no-server', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => write(ws, 'payload.json', JSON.stringify(QUESTION_PAYLOAD)), args: ['--update', '--key', 'k1', '--payload', 'payload.json'], env: env(), files: ['.platypus/questions/**'] },
  // A comp-led direction round with image generation (buildPath comp + toggle, canon exit present) owes a decision comp on every card, canon included, declined challengers excepted: --start refuses one that declares none before recording a hand or spawning a server, and --update refuses it before delivery.
  { id: 'question-start-direction-missing-comps', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => write(ws, 'payload.json', JSON.stringify(DIRECTION_NO_COMPS)), args: ['--start', '--no-open', '--key', 'k1', '--payload', 'payload.json'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-update-direction-missing-comps', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => { write(ws, '.platypus/questions/k1.state.json', JSON.stringify({ pid: process.pid, port: 1, url: 'http://127.0.0.1:1/' })); write(ws, 'payload.json', JSON.stringify({ ...DIRECTION_NO_COMPS, options: DIRECTION_NO_COMPS.options.map((o) => (o.id === 'assigned' ? { ...o, comp: '.platypus/mocks/decision/assigned.png' } : o)) })); }, args: ['--update', '--key', 'k1', '--payload', 'payload.json'], env: env(), files: ['.platypus/questions/**'] },
  { id: 'question-payload-no-options', verb: 'serve-question', workspace: 'ctx-empty', setup: (ws) => write(ws, 'payload.json', JSON.stringify({ title: 'no options' })), args: ['--payload', 'payload.json', '--no-open'], env: env(), files: ['.platypus/questions/**'] },
];

export default cases;
