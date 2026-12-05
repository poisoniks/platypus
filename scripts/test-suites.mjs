import fs from 'node:fs';
import path from 'node:path';

export const DEFAULT_SUITES = ['core', 'oracle', 'plugin-e2e'];
export const OPT_IN_SUITES = [
  'cli-remote-e2e',
  'skill-behavior',
  'skill-activation',
];

const COMMON_INFRA_PATTERNS = [
  /^package\.json$/,
  /^bun\.lock$/,
  /^scripts\/run-tests\.mjs$/,
  /^scripts\/test-suites\.mjs$/,
  /^scripts\/ci-test-plan\.mjs$/,
  /^scripts\/lib\/(process-group|test-orphan-reaper)\.mjs$/,
  /^\.github\/workflows\/ci\.yml$/,
];

export const SUITES = {
  core: {
    description: 'Build, provider transforms, hook manifests, plugin validators, and prose gates.',
    triggers: [
      ...COMMON_INFRA_PATTERNS,
      /^scripts\//,
      /^skill\/(SKILL\.src\.md|agents\/|reference\/|scripts\/|hermes-plugin\/)/,
      /^ENGINE_VERSION$/,
      /^README(\.npm)?\.md$/,
      /^\.github\/workflows\/release-engine\.yml$/,
      /^cli\/bin\//,
    ],
    commands: [
      {
        runner: 'bun',
        files: [
          'tests/build.test.js',
          'tests/lib/provider-blocks.test.js',
          'tests/lib/transformers/provider-blocks.test.js',
          'tests/lib/utils.test.js',
          'tests/lib/transformers/factory.test.js',
          'tests/lib/transformers/opencode-commands.test.js',
          'tests/lib/transformers/providers.test.js',
          'tests/root-commands-sync.test.js',
          'tests/validate-plugin-versions.test.js',
          'tests/validate-plugin-manifest.test.js',
          'tests/plugin-paths.test.js',
          'tests/release-engine-workflow.test.js',
          'tests/workflow-security.test.js',
        ],
      },
      {
        runner: 'node',
        timeoutMs: 180000,
        files: [
          'tests/ci-test-plan.test.mjs',
          'tests/rust-test-selection.test.mjs',
          'tests/cli-shim.test.mjs',
          'tests/check-engine-release.test.mjs',
          'tests/launcher-download.test.mjs',
          'tests/publish-platform-packages.test.mjs',
          'tests/try-branch.test.mjs',
          'tests/release-gates.test.mjs',
          'tests/release-publish-engine.test.mjs',
          'tests/release-publish-skill.test.mjs',
          'tests/archive-patch.test.mjs',
          'tests/hook-build.test.mjs',
          'tests/hook-build-windows.test.mjs',
          'tests/hermes-plugin.test.mjs',
          'tests/openai-plugin.test.mjs',
          'tests/cursor-plugin.test.mjs',
          'tests/process-group.test.mjs',
          'tests/release.test.mjs',
          'tests/bundle-signing.test.mjs',
          'tests/skill-reference.test.mjs',
          'tests/token-budget.test.mjs',
          'tests/lib/dev-keys.test.mjs',
          'tests/skill-behavior-harness.test.mjs',
          'tests/readme-gitignore.test.mjs',
          'tests/test-suites.test.mjs',
        ],
      },
    ],
  },
  oracle: {
    description: 'Oracle corpus replay against the engine binary; skips without a binary.',
    triggers: [
      ...COMMON_INFRA_PATTERNS,
      /^ENGINE_VERSION$/,
      /^tests\/oracle\//,
      /^tests\/fixtures\//,
      /^tests\/lib\/engine-bin\.mjs$/,
      /^skill\/(reference\/|scripts\/)/,
    ],
    commands: [
      {
        runner: 'node',
        timeoutMs: 900000,
        files: ['tests/oracle.test.mjs', 'tests/oracle/invocation.test.mjs'],
      },
    ],
  },
  'cli-remote-e2e': {
    description: 'Remote CLI install/update smoke (moved to the engine repo; no tests here).',
    optIn: true,
    triggers: [...COMMON_INFRA_PATTERNS],
    commands: [],
  },
  'plugin-e2e': {
    description: 'Install the committed ./plugin subtree into a real (sandboxed) Claude Code and assert skills, agents, and hooks all load. Skips when the claude CLI is not on PATH.',
    triggers: [
      ...COMMON_INFRA_PATTERNS,
      /^plugin\//,
      /^skill\/agents\//,
      /^scripts\/build\.js$/,
      /^scripts\/lib\/validate-plugin-manifest\.js$/,
      /^tests\/plugin-e2e\.test\.mjs$/,
    ],
    commands: [
      {
        runner: 'node',
        timeoutMs: 300000,
        forceExit: true,
        files: ['tests/plugin-e2e.test.mjs'],
      },
    ],
  },
  'skill-behavior': {
    description: 'LLM-backed protocol checkpoints, not full builds.',
    optIn: true,
    triggers: [
      ...COMMON_INFRA_PATTERNS,
      /^skill\/SKILL\.src\.md$/,
      /^skill\/reference\//,
      /^ENGINE_VERSION$/,
      /^tests\/skill-behavior\/(?!activation[.-])/,
    ],
    commands: [{
      runner: 'node',
      timeoutMs: 240000,
      wallClockMs: 1_800_000,
      files: ['tests/skill-behavior/scenarios.test.mjs'],
    }],
  },
  'skill-activation': {
    description: 'LLM-backed check that the skill description triggers on matching work and stays quiet otherwise.',
    optIn: true,
    triggers: [
      /^skill\/SKILL\.src\.md$/,
      /^tests\/skill-behavior\/(activation-cases|providers)\.mjs$/,
    ],
    commands: [{
      runner: 'node',
      timeoutMs: 900000,
      wallClockMs: 1_200_000,
      files: ['tests/skill-behavior/activation.eval.mjs'],
    }],
  },
};

function escapeRegExp(value) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

for (const suite of Object.values(SUITES)) {
  const ownFiles = suite.commands.flatMap((command) => command.files);
  suite.triggers = [
    ...(suite.triggers ?? []),
    ...ownFiles.map((file) => new RegExp(`^${escapeRegExp(file)}$`)),
  ];
}

export function expandSuites(requested) {
  const names = requested.length === 0 ? ['default'] : requested;
  const expanded = [];
  for (const name of names) {
    if (name === 'default' || name === 'all-local') {
      expanded.push(...DEFAULT_SUITES);
    } else if (name === 'all') {
      expanded.push(...DEFAULT_SUITES, ...OPT_IN_SUITES);
    } else if (SUITES[name]) {
      expanded.push(name);
    } else {
      throw new Error(`Unknown test suite "${name}". Run: node scripts/run-tests.mjs --list`);
    }
  }
  return [...new Set(expanded)];
}

export function suiteFiles(suiteNames) {
  const files = [];
  for (const name of suiteNames) {
    const suite = SUITES[name];
    if (!suite) throw new Error(`Unknown test suite "${name}"`);
    for (const command of suite.commands) {
      files.push(...command.files);
    }
  }
  return files;
}

export function findTestFiles(root = process.cwd()) {
  const out = [];
  const stack = [path.join(root, 'tests')];
  while (stack.length) {
    const dir = stack.pop();
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const abs = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        stack.push(abs);
      } else if (/\.test\.(js|mjs)$/.test(entry.name)) {
        out.push(path.relative(root, abs).split(path.sep).join('/'));
      }
    }
  }
  return out.sort();
}

export function matchesSuiteTriggers(suiteName, changedFiles) {
  const suite = SUITES[suiteName];
  if (!suite) throw new Error(`Unknown test suite "${suiteName}"`);
  return changedFiles.some((file) => suite.triggers?.some((pattern) => pattern.test(file)));
}
