#!/usr/bin/env node
// Tags and publishes a GitHub release for one of the independently versioned
// components: skill, cli, engine.
//
// Usage: node scripts/release.mjs <skill|cli|engine> [--channel beta] [--dry-run]
//
// --channel beta (skill and cli): release from the unmerged release/… branch as
// a GitHub prerelease, for the beta pointer and npm's beta tag (REN-2897).
//
// `engine` is different: it only tags `engine-v<ENGINE_VERSION>` and pushes the
// tag; .github/workflows/release-engine.yml builds the five binaries and
// publishes the GitHub Release. It has no changelog entry and no local
// artifacts.
//
// Refuses on a dirty tree, an unpushed HEAD, or a missing changelog entry.
// For the skill component, also reruns `bun run build:release` and refuses if the
// regenerated harness directories drift from what is committed.

import { readFileSync, writeFileSync, unlinkSync, existsSync } from 'node:fs';
import { execSync, spawnSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkEngineRelease } from './check-engine-release.mjs';
import { readEngineVersion } from './fetch-engine.mjs';
import { signReleaseBundle } from './sign-bundle.mjs';
import { lockGate } from './release-gates.mjs';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

const COMPONENTS = {
  skill: {
    manifest: '.claude-plugin/plugin.json',
    sibling: '.claude-plugin/marketplace.json',
    siblingVersion: (m) => m.plugins?.[0]?.version,
    tagPrefix: 'skill-v',
    label: 'Skill',
    changelogLabel: 'v',
    // The skill's launcher and `platypus install` dead-end without the engine
    // release for the pinned ENGINE_VERSION. Enforce release order (D4).
    engineGated: true,
    buildCmd: 'bun run build:release',
    artifacts: ['dist/universal.zip'],
    // The ChatGPT listing is uploaded by hand and lags every release it misses (#1023).
    postReleaseHint:
      'Run `bun run release:cli` and `npm publish` at this version, then upload `dist/openai-plugin.zip` to the OpenAI plugin submission (docs/openai-plugin-submission.md) to update the ChatGPT listing.',
    tweetHeader: (v) => `Platypus v${v} is out.`,
    tweetCta: 'Install / update: npx @poisoniks/platypus install',
  },
  cli: {
    manifest: 'package.json',
    tagPrefix: 'cli-v',
    label: 'CLI',
    changelogLabel: 'CLI v',
    // The npm shim resolves the engine binary through the @poisoniks/platypus-cli-<os>-<arch>
    // platform packages (pinned at ENGINE_VERSION) and the dist channel; publishing
    // it before those exist strands `npx @poisoniks/platypus`. Enforce release order (D4).
    engineGated: true,
    buildCmd: null,
    artifacts: [],
    postReleaseHint: 'Run `npm publish` next to push the package to the npm registry.',
    tweetHeader: (v) => `Platypus CLI v${v} is out.`,
    tweetCta: 'npm i -g @poisoniks/platypus',
  },
  engine: {
    // Version comes from the root ENGINE_VERSION file, not a JSON manifest;
    // releaseEngine() below owns this component's whole flow.
    manifest: 'ENGINE_VERSION',
    tagPrefix: 'engine-v',
    label: 'Engine',
  },
};

const REPO_URL = 'https://github.com/poisoniks/platypus';
const TWEET_LIMIT = 280;

const args = process.argv.slice(2);
const dryRun = args.includes('--dry-run');
// --channel beta|stable (also --channel=beta). Its value is not the component.
let channel = 'stable';
const channelAt = args.findIndex((a) => a === '--channel' || a.startsWith('--channel='));
if (channelAt !== -1) {
  channel = args[channelAt].includes('=') ? args[channelAt].split('=')[1] : args[channelAt + 1];
  args.splice(channelAt, args[channelAt].includes('=') ? 1 : 2);
}
const component = args.find((a) => !a.startsWith('--'));

if (!component || !COMPONENTS[component]) {
  console.error('usage: release.mjs <skill|cli|engine> [--channel beta] [--dry-run]');
  process.exit(1);
}
if (channel !== 'stable' && channel !== 'beta') {
  console.error(`✗ Unknown channel ${JSON.stringify(channel ?? '')}. Use --channel beta, or leave it out for stable.`);
  process.exit(1);
}
const beta = channel === 'beta';
if (beta && component !== 'skill' && component !== 'cli') {
  console.error(`✗ --channel beta applies to the skill and the CLI; the ${component} release has no channel.`);
  process.exit(1);
}
const cfg = COMPONENTS[component];

if (component === 'engine') {
  await releaseEngine();
  process.exit(0);
}

function fail(msg) {
  console.error(`✗ ${msg}`);
  process.exit(1);
}
function ok(msg) {
  console.log(`✓ ${msg}`);
}
function step(msg) {
  console.log(`\n→ ${msg}`);
}
function run(cmd) {
  return execSync(cmd, { cwd: repoRoot, encoding: 'utf8' }).trim();
}
function runMutating(cmd) {
  if (dryRun) {
    console.log(`  [dry-run] ${cmd}`);
    return;
  }
  execSync(cmd, { cwd: repoRoot, stdio: 'inherit' });
}

step(`Reading version from ${cfg.manifest}`);
const manifest = JSON.parse(readFileSync(path.join(repoRoot, cfg.manifest), 'utf8'));
const version = manifest.version;
if (!version) fail(`No version field in ${cfg.manifest}`);
ok(`${cfg.label} ${version}`);

// A beta release is tagged and released from its release branch, which is never
// merged to main before promotion: marketplace and `npx skills` installs read the
// generated copies and manifests on main, so a merge would ship it to stable
// (REN-2897). Refuse anywhere that would already have leaked.
if (beta) {
  step('Checking this beta release has not reached main');
  const branch = run('git rev-parse --abbrev-ref HEAD');
  if (!branch.startsWith('release/')) {
    fail(`A beta release runs from its release/… branch, not ${branch}. Main must keep the last stable copies until promotion.`);
  }
  try {
    execSync('git fetch -q origin main', { cwd: repoRoot, stdio: 'ignore' });
  } catch {
    fail('Could not fetch origin/main to check that this release has not reached it.');
  }
  let onMain = false;
  try {
    execSync('git merge-base --is-ancestor HEAD FETCH_HEAD', { cwd: repoRoot, stdio: 'ignore' });
    onMain = true;
  } catch {}
  if (onMain) fail(`HEAD is already on main, so ${cfg.label} ${version}'s copies are already what stable installs read. A beta release is tagged before its branch merges.`);
  let mainVersion;
  try {
    mainVersion = JSON.parse(run(`git show FETCH_HEAD:${cfg.manifest}`)).version;
  } catch {}
  if (mainVersion === version) fail(`main's ${cfg.manifest} already says ${version}: the release branch was merged, so stable already has it.`);
  if (component === 'cli' && manifest.publishConfig?.tag !== 'beta') {
    fail('package.json needs "publishConfig": {"tag": "beta"} on the release branch, so `npm publish` lands on the beta dist-tag and cannot move latest.');
  }
  ok(`${branch} is not on main${component === 'cli' ? '; npm publishes to the beta tag' : ''}`);
}

// The beta publishConfig belongs to the release branch only: on a stable CLI
// release it would send `npm publish` to the beta tag and leave stable users behind.
if (!beta && component === 'cli' && manifest.publishConfig?.tag === 'beta') {
  fail('package.json still has "publishConfig": {"tag": "beta"}, so npm publish would land on the beta tag. Release with --channel beta, or remove it for a stable release (the promote pull request removes it).');
}

if (cfg.sibling) {
  const sibling = JSON.parse(readFileSync(path.join(repoRoot, cfg.sibling), 'utf8'));
  const siblingVersion = cfg.siblingVersion(sibling);
  if (siblingVersion !== version) {
    fail(`${cfg.manifest} (${version}) and ${cfg.sibling} (${siblingVersion}) disagree. Bump both.`);
  }
  ok(`${cfg.sibling} agrees`);
}


// Engine source guard (#813). The binary every machine downloads is built from
// the engine-v<ENGINE_VERSION> tag, so pinning it from a tree whose engine
// source moved on ships a binary the release tag's source no longer describes.
// It runs before the asset probe below. The local tag must be origin's, the one
// CI built from, or the diff would compare against the wrong tree. Diffing
// against the working tree (not HEAD) counts tracked uncommitted edits too. Set
// PLATYPUS_SKIP_ENGINE_SOURCE_CHECK=1 only when the changes cannot reach the
// shipped binary, such as test-only edits under crates/. The paths outside the
// workspace are the files the crates compile in with include_str! or
// include_bytes!; tests/release.test.mjs fails when one is missing here.
const ENGINE_SOURCE_PATHS = [
  'crates', 'Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml',
  'scripts/bundle-signing-keys.json',
];
if (cfg.engineGated && process.env.PLATYPUS_SKIP_ENGINE_SOURCE_CHECK !== '1') {
  const engineTag = `engine-v${readEngineVersion(repoRoot)}`;
  step(`Verifying engine source is unchanged since ${engineTag}`);
  const originTag = run(`git ls-remote --tags origin "refs/tags/${engineTag}"`).split('\t')[0];
  if (!originTag) fail(`origin has no ${engineTag} tag. Release the engine first (bun run release:engine).`);
  let localTag = '';
  try {
    localTag = run(`git rev-parse -q --verify "refs/tags/${engineTag}"`);
  } catch {}
  if (localTag !== originTag) {
    fail(
      `${localTag ? `Local tag ${engineTag} differs from origin's` : `Tag ${engineTag} is not available locally`}, ` +
      `so the engine source cannot be compared to it. Run \`git fetch --force origin tag ${engineTag}\`, then retry.`
    );
  }
  const changed = run(`git diff --name-only refs/tags/${engineTag} -- ${ENGINE_SOURCE_PATHS.map((p) => `"${p}"`).join(' ')}`);
  if (changed) {
    fail(
      `Refusing to release ${cfg.label} ${version}: the engine source changed since ${engineTag}:\n` +
      changed.split('\n').map((file) => `    · ${file}`).join('\n') + '\n' +
      '  Bump ENGINE_VERSION and release the engine first (bun run release:engine), then the platform packages, then this.\n' +
      '  A listed file that is only an uncommitted local edit needs stashing or discarding instead.'
    );
  }
  ok(`engine source unchanged since ${engineTag}`);
} else if (cfg.engineGated) {
  step('Skipping engine source guard (PLATYPUS_SKIP_ENGINE_SOURCE_CHECK=1)');
}

// Release-order guard (triage decision D4). Engine-gated components refuse to
// tag/publish until the engine release for the pinned ENGINE_VERSION is fully
// live: the five engine-v<version> release binaries + .sha256 and the five @poisoniks/platypus-cli-<os>-<arch>
// npm platform packages. Without this the launcher, the npm shim, and
// `platypus install` all dead-end. Set PLATYPUS_SKIP_ENGINE_CHECK=1 only
// when you know the assets exist and the registry probe is unreachable.
if (cfg.engineGated && process.env.PLATYPUS_SKIP_ENGINE_CHECK !== '1') {
  const engineVersion = readEngineVersion(repoRoot);
  step(`Verifying engine v${engineVersion} release assets are published (D4 release-order guard)`);
  const result = await checkEngineRelease({ version: engineVersion });
  if (!result.ok) {
    console.error('✗ Engine release is incomplete. Missing assets:');
    for (const m of result.missing) console.error(`    · ${m.what}\n        ${m.url}`);
    fail(
      `Refusing to release ${cfg.label} ${version}: engine v${engineVersion} is not fully published.\n` +
      `  Publish engine v${engineVersion} (bun run release:engine) AND the five @poisoniks/platypus-cli-<os>-<arch>\n` +
      '  npm platform packages first. Ordering: engine release → platform packages → skill/CLI release.\n' +
      '  See CLAUDE.md "Releases" and the engine repo docs/REVIEW-TRIAGE.md D4.'
    );
  }
  ok(`engine v${engineVersion} release assets all present`);
} else if (cfg.engineGated) {
  step('Skipping engine release-order guard (PLATYPUS_SKIP_ENGINE_CHECK=1)');
}

const tag = `${cfg.tagPrefix}${version}`;

step('Checking working tree is clean');
const status = run('git status --porcelain');
if (status) fail(`Working tree is dirty. Commit or stash first:\n${status}`);
ok('clean');

if (cfg.buildCmd) {
  step(`Rebuilding outputs (${cfg.buildCmd})`);
  if (dryRun) {
    console.log(`  [dry-run] ${cfg.buildCmd}`);
  } else {
    execSync(cfg.buildCmd, { cwd: repoRoot, stdio: 'inherit' });
    const postBuild = run('git status --porcelain');
    if (postBuild) {
      fail(`Build produced uncommitted changes. Run \`${cfg.buildCmd}\`, commit the result, then re-run.\n${postBuild}`);
    }
    ok('build outputs match source');
  }
}

step('Checking HEAD is pushed to origin');
const branch = run('git rev-parse --abbrev-ref HEAD');
const head = run('git rev-parse HEAD');
let remoteHead;
try {
  remoteHead = run(`git rev-parse origin/${branch}`);
} catch {
  fail(`No tracking branch origin/${branch}. Push first.`);
}
if (head !== remoteHead) fail(`HEAD is ahead of origin/${branch}. Push your commits first.`);
ok(`origin/${branch} matches HEAD`);

step(`Verifying tag ${tag} does not already exist`);
let localTagExists = false;
try {
  run(`git rev-parse -q --verify "refs/tags/${tag}"`);
  localTagExists = true;
} catch {}
if (localTagExists) fail(`Tag ${tag} already exists locally.`);
const remoteTags = run('git ls-remote --tags origin');
if (remoteTags.split('\n').some((line) => line.endsWith(`refs/tags/${tag}`))) {
  fail(`Tag ${tag} already exists on origin.`);
}
ok('tag is free');

step(`Extracting changelog entry for "${cfg.changelogLabel}${version}"`);
const changelogCandidates = [
  path.join(repoRoot, 'CHANGELOG.md'),
  path.join(repoRoot, 'site/pages/changelog.astro'),
  path.join(repoRoot, '..', 'platypus-site', 'site/pages/changelog.astro'),
];
const changelogSource = changelogCandidates.find(p => existsSync(p)) || changelogCandidates[0];
const changelogRaw = readFileSync(changelogSource, 'utf8');
let notes;
let entryHtml = '';
if (changelogSource.toLowerCase().endsWith('.md')) {
  const label = `${cfg.changelogLabel}${version}`;
  const escaped = label.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const headingRe = new RegExp(`^##\\s+(?:\\[)?${escaped}(?:\\])?(?:\\s[^\\n]*)?$`, 'm');
  const match = headingRe.exec(changelogRaw);
  if (!match) {
    fail(`No changelog entry found for "${label}" in ${path.relative(repoRoot, changelogSource)}. Add one before releasing.`);
  }
  const afterHeading = changelogRaw.slice(match.index + match[0].length);
  const nextHeading = afterHeading.search(/^##\s+/m);
  notes = (nextHeading === -1 ? afterHeading : afterHeading.slice(0, nextHeading)).trim();
  if (!notes) {
    fail(`The changelog entry for "${label}" in ${path.relative(repoRoot, changelogSource)} is empty.`);
  }
} else {
  const expectedHeader = `<span class="cf-version">${cfg.changelogLabel}${version}</span>`;
  const headerIdx = changelogRaw.indexOf(expectedHeader);
  if (headerIdx === -1) {
    fail(`No changelog entry found for "${cfg.changelogLabel}${version}" in site/pages/changelog.astro. Add one before releasing.`);
  }

  const articleEnd = changelogRaw.indexOf('</article>', headerIdx);
  if (articleEnd === -1) fail('Changelog entry markup is malformed.');
  // EVERY list in the entry, not the first. A long release is grouped into
  // themed <ul>s behind cf-group labels, and taking only the first published one
  // theme and silently dropped the rest.
  const entryScope = changelogRaw.slice(headerIdx, articleEnd);
  const lists = entryScope.match(/<ul class="cf-items">[\s\S]*?<\/ul>/g);
  if (!lists || !lists.length) {
    // An unclosed list and a missing one are different repairs, so they get
    // different messages. Reporting "no list" for markup that plainly has one
    // sends you looking for the wrong thing.
    const opened = entryScope.includes('<ul class="cf-items">');
    fail(opened
      ? `The changelog entry for "${cfg.changelogLabel}${version}" opens a <ul class="cf-items"> that is never closed inside its <article>. Fix the markup.`
      : `The changelog entry for "${cfg.changelogLabel}${version}" has no <ul class="cf-items"> of its own. `
        + 'Its bullets are in a list this script cannot read, and no notes would ship.');
  }
  entryHtml = lists.join('\n');

  notes = htmlToMarkdown(entryHtml);
}
ok('extracted');

step('Verifying release artifacts exist');
for (const artifact of cfg.artifacts) {
  const abs = path.join(repoRoot, artifact);
  if (!existsSync(abs)) fail(`Missing artifact: ${artifact}`);
  ok(artifact);
}

// Sign the final rebuilt bytes before any tag or upload. Dry runs do not
// unlock 1Password or write a signature; they only show the publishing plan.
if (component === 'skill') {
  const signatureArtifact = 'dist/universal.zip.sig.json';
  step('Signing universal.zip with the trusted 1Password release key');
  if (dryRun) {
    console.log('  [dry-run] Sign dist/universal.zip (1Password is not accessed)');
  } else {
    try {
      signReleaseBundle({ zipPath: path.join(repoRoot, 'dist/universal.zip'), version });
    } catch (error) {
      fail(error.message);
    }
    if (!existsSync(path.join(repoRoot, signatureArtifact))) fail(`Missing artifact: ${signatureArtifact}`);
    ok('signature verified locally');
  }
  cfg.artifacts.push(signatureArtifact);
}

console.log('\n--- Release notes preview ---');
console.log(notes);
console.log('--- end preview ---\n');

step(`Creating annotated tag ${tag}`);
const tagMessageFile = path.join(repoRoot, '.release-tag-msg.tmp');
const releaseNotesFile = path.join(repoRoot, '.release-notes.tmp.md');
if (!dryRun) {
  writeFileSync(tagMessageFile, `${cfg.label} ${version}\n\n${notes}\n`);
  writeFileSync(releaseNotesFile, notes);
}
try {
  runMutating(`git tag -a ${tag} -F "${tagMessageFile}"`);
  runMutating(`git push origin ${tag}`);

  step(`Creating GitHub release ${tag}`);
  const artifactArgs = cfg.artifacts.map((a) => `"${a}"`).join(' ');
  const title = `${cfg.label} ${version}${beta ? ' (beta)' : ''}`;
  // A beta is a prerelease and never GitHub's "latest" release. Non-skill
  // releases (CLI) also pass --latest=false so /releases/latest stays on skill-v*.
  const releaseFlags = beta
    ? ' --prerelease --latest=false'
    : component !== 'skill'
      ? ' --latest=false'
      : '';
  const ghCmd = `gh release create ${tag} --title "${title}" --notes-file "${releaseNotesFile}"${releaseFlags}${artifactArgs ? ' ' + artifactArgs : ''}`;
  if (dryRun) {
    console.log(`  [dry-run] ${ghCmd}`);
  } else if (spawnSync('gh', ['--version'], { stdio: 'ignore' }).status === 0) {
    execSync(ghCmd, { cwd: repoRoot, stdio: 'inherit' });
  } else {
    await createGithubReleaseApi({
      tag,
      title,
      notes,
      prerelease: beta,
      makeLatest: !beta && component === 'skill',
      artifacts: cfg.artifacts,
    });
  }

} finally {
  if (!dryRun) {
    try { unlinkSync(tagMessageFile); } catch {}
    try { unlinkSync(releaseNotesFile); } catch {}
  }
}

console.log(`\n✓ ${cfg.label} ${version} released as ${tag}`);

if (beta) {
  console.log('\n→ Beta next steps (the stable pointer and npm latest stay where they are):');
  if (component === 'skill') {
    console.log(`  Then the CLI: node scripts/release.mjs cli --channel beta from this branch, and npm publish (publishConfig sends it to the beta tag).`);
  } else {
    console.log('  npm publish from this branch: publishConfig.tag sends it to the beta dist-tag.');
    console.log(`  Check: npm view platypus@beta version should print ${version}, and npm view platypus version should not.`);
  }
}
if (cfg.postReleaseHint && !beta) {
  console.log(`\n→ Next step: ${cfg.postReleaseHint}`);
}

const tweet = renderTweet(cfg, version, entryHtml, tag, notes);
console.log(`\n--- Tweet (${tweet.length}/${TWEET_LIMIT} chars) for @platypus_ai ---`);
console.log(tweet);
console.log('--- end tweet ---');

// Pull the bold lead text from each changelog bullet. Each <li> reads
// "<strong>Headline.</strong> Body...", so the strong text alone is a
// tweet-grade summary. Returns a list ordered by appearance.
function extractHighlights(entryHtml, notes = '') {
  const highlights = [];
  if (entryHtml) {
    const liRe = /<li>([\s\S]*?)<\/li>/g;
    let match;
    while ((match = liRe.exec(entryHtml))) {
      const strong = match[1].match(/<strong>([\s\S]*?)<\/strong>/);
      if (!strong) continue;
      const text = strong[1]
        .replace(/<[^>]+>/g, '')
        .replace(/&times;/g, '×')
        .replace(/&amp;/g, '&')
        .replace(/&lt;/g, '<')
        .replace(/&gt;/g, '>')
        .replace(/&quot;/g, '"')
        .replace(/&#39;/g, "'")
        .replace(/\s+/g, ' ')
        .replace(/[.!?]+\s*$/, '')
        .trim();
      if (text) highlights.push(text);
    }
  } else if (notes) {
    for (const line of notes.split(/\r?\n/)) {
      const m = line.match(/^\s*[-*]\s+(?:\*\*([^*]+)\*\*|([^\n]+))/);
      if (!m) continue;
      const text = (m[1] || m[2]).replace(/[.!?]+\s*$/, '').trim();
      if (text) highlights.push(text);
    }
  }
  return highlights;
}

function renderTweet(cfg, version, entryHtml, tag, notes = '') {
  const releaseUrl = `${REPO_URL}/releases/tag/${tag}`;
  const header = cfg.tweetHeader(version);
  const highlights = extractHighlights(entryHtml, notes);
  const tail = [cfg.tweetCta, releaseUrl].filter(Boolean).join('\n');

  // Greedy: include as many highlights as fit. Always include the URL.
  let bullets = '';
  const bulletPrefix = '• ';
  for (const h of highlights) {
    const candidate = bullets + bulletPrefix + h + '\n';
    const draft = [header, '', candidate.trimEnd(), '', tail].join('\n');
    if (draft.length > TWEET_LIMIT) break;
    bullets = candidate;
  }

  // Fallback if even the first highlight overflows: drop bullets entirely.
  if (!bullets) {
    return [header, '', tail].join('\n');
  }
  return [header, '', bullets.trimEnd(), '', tail].join('\n');
}

function htmlToMarkdown(html) {
  let md = html;
  md = md.replace(/<div class="changelog-version-header"[\s\S]*?<\/div>/, '');
  md = md.replace(/<li>([\s\S]*?)<\/li>/g, (_, inner) => `- ${inner.trim()}\n`);
  md = md.replace(/<strong>([\s\S]*?)<\/strong>/g, '**$1**');
  md = md.replace(/<code>([\s\S]*?)<\/code>/g, '`$1`');
  md = md.replace(/<a\s+href="([^"]+)"[^>]*>([\s\S]*?)<\/a>/g, '[$2]($1)');
  md = md.replace(/<\/?(ul|div|span)[^>]*>/g, '');
  md = md.replace(/&times;/g, '×');
  md = md.replace(/&amp;/g, '&');
  md = md.replace(/&lt;/g, '<');
  md = md.replace(/&gt;/g, '>');
  md = md.replace(/&quot;/g, '"');
  md = md.replace(/&#39;/g, "'");
  md = md.replace(/^[ \t]+/gm, '');
  md = md.replace(/[ \t]+\n/g, '\n');
  md = md.replace(/\n{3,}/g, '\n\n');
  return md.trim();
}


async function createGithubReleaseApi({ tag, title, notes, prerelease, makeLatest, artifacts }) {
  const token = process.env.GH_TOKEN || process.env.GITHUB_TOKEN || process.env.GITHUB_PLATYPUS_PAT;
  if (!token) {
    fail('gh CLI is not installed and no GH_TOKEN, GITHUB_TOKEN, or GITHUB_PLATYPUS_PAT is set.');
  }
  const repoPath = REPO_URL.replace(/^https:\/\/github\.com\//, '');
  const headers = {
    Authorization: `Bearer ${token}`,
    Accept: 'application/vnd.github+json',
    'User-Agent': 'platypus-release',
    'X-GitHub-Api-Version': '2022-11-28',
  };
  const hasArtifacts = artifacts.length > 0;
  const createRes = await fetch(`https://api.github.com/repos/${repoPath}/releases`, {
    method: 'POST',
    headers: { ...headers, 'Content-Type': 'application/json' },
    body: JSON.stringify({
      tag_name: tag,
      name: title,
      body: notes,
      draft: hasArtifacts,
      prerelease,
      make_latest: makeLatest ? 'true' : 'false',
    }),
  });
  if (!createRes.ok) {
    fail(`GitHub release create failed (${createRes.status}): ${await createRes.text()}`);
  }
  const release = await createRes.json();
  if (!hasArtifacts) return;

  const uploadBase = release.upload_url.replace(/\{.*$/, '');
  try {
    for (const rel of artifacts) {
      const abs = path.join(repoRoot, rel);
      const name = path.basename(rel);
      const bytes = readFileSync(abs);
      const contentType = name.endsWith('.json') ? 'application/json' : 'application/octet-stream';
      const upRes = await fetch(`${uploadBase}?name=${encodeURIComponent(name)}`, {
        method: 'POST',
        headers: { ...headers, 'Content-Type': contentType },
        body: bytes,
      });
      if (!upRes.ok) {
        throw new Error(`Upload failed for ${name} (${upRes.status}): ${await upRes.text()}`);
      }
      ok(`uploaded ${name}`);
    }
    const pubRes = await fetch(release.url, {
      method: 'PATCH',
      headers: { ...headers, 'Content-Type': 'application/json' },
      body: JSON.stringify({ draft: false, make_latest: makeLatest ? 'true' : 'false' }),
    });
    if (!pubRes.ok) {
      throw new Error(`Failed to publish draft release (${pubRes.status}): ${await pubRes.text()}`);
    }
  } catch (err) {
    await fetch(release.url, { method: 'DELETE', headers }).catch(() => {});
    fail(err.message);
  }
}

// The engine release: verify, tag, push. CI does the building and publishing
// (release-engine.yml), so the maintainer's machine never needs five
// toolchains. The whole workspace builds from source, so there is nothing to
// fetch and nothing to order ahead of it.
async function releaseEngine() {
  step('Reading version from ENGINE_VERSION');
  const version = readEngineVersion(repoRoot);
  if (!/^\d+\.\d+\.\d+/.test(version)) fail(`ENGINE_VERSION "${version}" is not a version`);
  ok(`Engine ${version}`);

  step('Checking package.json optionalDependencies pin the same engine version');
  const pkg = JSON.parse(readFileSync(path.join(repoRoot, 'package.json'), 'utf8'));
  const pins = Object.entries(pkg.optionalDependencies || {}).filter(([name]) => name.startsWith('@poisoniks/platypus-cli-'));
  const wrong = pins.filter(([, range]) => String(range).replace(/^[^\d]*/, '') !== version);
  if (wrong.length) fail(`package.json pins ${wrong.map(([n, r]) => `${n}@${r}`).join(', ')}; expected ${version}. Bump them with ENGINE_VERSION.`);
  ok(`${pins.length} platform package pins agree`);

  // The release binary is built from this tree; a lock the version bump left
  // behind makes every `cargo build --locked` refuse (the 0.1.35 bump did).
  // Skipped where there is no workspace, as in most release-test fixtures.
  if (existsSync(path.join(repoRoot, 'Cargo.toml'))) {
    step('Checking Cargo.lock matches the workspace manifests');
    const lock = lockGate(repoRoot);
    if (!lock.ok) fail(lock.detail.replace(/^could not/, 'Could not'));
    ok(lock.detail);
  }

  const tag = `${cfg.tagPrefix}${version}`;

  step('Checking working tree is clean');
  const status = run('git status --porcelain');
  if (status) fail(`Working tree is dirty. Commit or stash first:\n${status}`);
  ok('clean');

  step('Checking HEAD is pushed to origin');
  const branch = run('git rev-parse --abbrev-ref HEAD');
  const head = run('git rev-parse HEAD');
  let remoteHead;
  try {
    remoteHead = run(`git rev-parse origin/${branch}`);
  } catch {
    fail(`No tracking branch origin/${branch}. Push first.`);
  }
  if (head !== remoteHead) fail(`HEAD is ahead of origin/${branch}. Push your commits first.`);
  ok(`origin/${branch} matches HEAD`);

  step(`Verifying tag ${tag} does not already exist`);
  let localTagExists = false;
  try {
    run(`git rev-parse -q --verify "refs/tags/${tag}"`);
    localTagExists = true;
  } catch {}
  if (localTagExists) fail(`Tag ${tag} already exists locally.`);
  const remoteTags = run('git ls-remote --tags origin');
  if (remoteTags.split('\n').some((line) => line.endsWith(`refs/tags/${tag}`))) {
    fail(`Tag ${tag} already exists on origin.`);
  }
  ok('tag is free');

  step(`Creating annotated tag ${tag}`);
  runMutating(`git tag -a ${tag} -m "Engine ${version}"`);
  runMutating(`git push origin ${tag}`);

  console.log(`\n✓ Engine ${version} tagged as ${tag}`);
  console.log(`\n→ Next step: watch the release-engine workflow (${REPO_URL}/actions/workflows/release-engine.yml).`);
  console.log(`  It publishes the five binaries + .sha256 as ${REPO_URL}/releases/tag/${tag}.`);
  console.log('  Then publish the five @poisoniks/platypus-cli-<os>-<arch> npm platform packages with `bun run release:platform-packages`, then release the CLI/skill.');
}
