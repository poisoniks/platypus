import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';

const SCRIPT = 'scripts/ci-test-plan.mjs';

describe('ci-test-plan', () => {
  it('configures the skill-behavior job with multi-family API keys', () => {
    const workflow = readFileSync('.github/workflows/ci.yml', 'utf8');
    const protocol = workflow.split('\n  skill-behavior:')[1] ?? '';
    assert.match(protocol, /bun run fetch:engine/);
    assert.doesNotMatch(protocol, /PLATYPUS_SKILL_BEHAVIOR_MODELS:/, 'protocol coverage must retain the multi-family defaults');
    assert.match(protocol, /GOOGLE_CLOUD_API_KEY:/);
    assert.match(protocol, /ANTHROPIC_API_KEY:/);
  });

  it('keeps docs-only pull requests on the core suite', () => {
    const outputs = runPlan({
      GITHUB_EVENT_NAME: 'pull_request',
      CI_CHANGED_FILES: 'README.md',
    });

    assert.equal(outputs.core, 'true');
    assert.equal(outputs.oracle, 'false');
    assert.equal(outputs.rust, 'false');
    assert.equal(outputs.launcher_windows, 'false');
    assert.equal(outputs.cli_shim_floor, 'false');
    assert.equal(outputs.skill_behavior, 'false');
  });

  it('routes engine and oracle changes to rust and oracle suites independently', () => {
    const rustOutputs = runPlan({
      GITHUB_EVENT_NAME: 'pull_request',
      CI_CHANGED_FILES: 'crates/cli/src/main.rs',
    });

    assert.equal(rustOutputs.core, 'true');
    assert.equal(rustOutputs.rust, 'true');
    assert.equal(rustOutputs.oracle, 'false');

    const oracleOutputs = runPlan({
      GITHUB_EVENT_NAME: 'pull_request',
      CI_CHANGED_FILES: 'tests/oracle/cases/context.mjs',
    });

    assert.equal(oracleOutputs.oracle, 'true');
    assert.equal(oracleOutputs.rust, 'false');
  });

  it('routes launcher and cli shim changes to their gated jobs', () => {
    const launcherOutputs = runPlan({
      GITHUB_EVENT_NAME: 'pull_request',
      CI_CHANGED_FILES: 'skill/scripts/platypus.cmd',
    });
    assert.equal(launcherOutputs.launcher_windows, 'true');
    assert.equal(launcherOutputs.cli_shim_floor, 'false');

    const shimOutputs = runPlan({
      GITHUB_EVENT_NAME: 'pull_request',
      CI_CHANGED_FILES: 'cli/bin/cli.js',
    });
    assert.equal(shimOutputs.cli_shim_floor, 'true');
    assert.equal(shimOutputs.launcher_windows, 'false');
  });

  it('routes skill setup changes to the skill behavior lane', () => {
    const outputs = runPlan({
      GITHUB_EVENT_NAME: 'pull_request',
      CI_CHANGED_FILES: 'skill/SKILL.src.md',
    });

    assert.equal(outputs.skill_behavior, 'true');
    assert.equal(outputs.rust, 'false');
  });

  it('uses changed-file gating on push without forcing opt-in E2E suites', () => {
    const outputs = runPlan({
      GITHUB_EVENT_NAME: 'push',
      CI_CHANGED_FILES: 'README.md',
    });

    assert.equal(outputs.core, 'true');
    assert.equal(outputs.oracle, 'false');
    assert.equal(outputs.rust, 'false');
    assert.equal(outputs.launcher_windows, 'false');
    assert.equal(outputs.cli_shim_floor, 'false');
    assert.equal(outputs.skill_behavior, 'false');
  });

  it('enables suites on manual dispatch', () => {
    const outputs = runPlan({
      GITHUB_EVENT_NAME: 'workflow_dispatch',
      CI_CHANGED_FILES: 'README.md',
    });

    assert.equal(outputs.skill_behavior, 'true');
    assert.equal(outputs.oracle, 'true');
    assert.equal(outputs.rust, 'true');
    assert.equal(outputs.launcher_windows, 'true');
    assert.equal(outputs.cli_shim_floor, 'true');
  });

  it('exposes planned suite outputs to workflow jobs', () => {
    const workflow = readFileSync('.github/workflows/ci.yml', 'utf-8');

    assert.match(workflow, /oracle:\s*\$\{\{\s*steps\.plan\.outputs\.oracle\s*\}\}/);
    assert.match(workflow, /launcher_windows:\s*\$\{\{\s*steps\.plan\.outputs\.launcher_windows\s*\}\}/);
    assert.match(workflow, /cli_shim_floor:\s*\$\{\{\s*steps\.plan\.outputs\.cli_shim_floor\s*\}\}/);
    assert.match(workflow, /skill_behavior:\s*\$\{\{\s*steps\.plan\.outputs\.skill_behavior\s*\}\}/);
    assert.match(workflow, /\n  oracle:/);
    assert.match(workflow, /\n  skill-behavior:/);
  });

  it('schedule events run only the deterministic suites', () => {
    const outputs = runPlan({ GITHUB_EVENT_NAME: 'schedule' });
    assert.equal(outputs.core, 'true');
    assert.equal(outputs.oracle, 'true');
    assert.equal(outputs.rust, 'true');
    assert.equal(outputs.launcher_windows, 'true');
    assert.equal(outputs.cli_shim_floor, 'true');
    assert.equal(outputs.skill_behavior, 'false');
  });

});

function runPlan(env) {
  const tmp = mkdtempSync(join(tmpdir(), 'platypus-ci-plan-'));
  const outputPath = join(tmp, 'github-output');
  try {
    const result = spawnSync(process.execPath, [SCRIPT], {
      cwd: process.cwd(),
      encoding: 'utf-8',
      env: {
        ...process.env,
        GITHUB_OUTPUT: outputPath,
        ...env,
      },
    });
    assert.equal(result.status, 0, result.stderr || result.stdout);
    return Object.fromEntries(
      readFileSync(outputPath, 'utf-8')
        .trim()
        .split(/\r?\n/)
        .filter(Boolean)
        .map((line) => line.split('=')),
    );
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
}
