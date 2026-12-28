#!/usr/bin/env node
import fs from 'node:fs';
import { execFileSync } from 'node:child_process';
import { DEFAULT_SUITES, matchesSuiteTriggers } from './test-suites.mjs';

const eventName = process.env.GITHUB_EVENT_NAME || '';
const localNoChanges = !eventName && !process.env.CI_CHANGED_FILES;
const isSchedule = eventName === 'schedule';
const changedFiles = localNoChanges || isSchedule ? [] : getChangedFiles();
const forceDeterministic = localNoChanges || isSchedule || eventName === 'workflow_dispatch';
const forceOptIn = eventName === 'workflow_dispatch';
const RUST_PATTERNS = [
  /^crates\//,
  /^Cargo\.(toml|lock)$/,
  /^rust-toolchain\.toml$/,
  /^\.github\/workflows\/ci\.yml$/,
];
const LAUNCHER_WINDOWS_PATTERNS = [
  /^skill\/scripts\//,
  /^scripts\/lib\/transformers\/hooks\.js$/,
  /^tests\/launcher-download\.test\.mjs$/,
  /^tests\/hook-build-windows\.test\.mjs$/,
  /^\.github\/workflows\/ci\.yml$/,
  /^scripts\/ci-test-plan\.mjs$/,
];
const CLI_SHIM_FLOOR_PATTERNS = [
  /^cli\/bin\//,
  /^package\.json$/,
  /^skill\/scripts\/engine-checksums\.txt$/,
  /^tests\/cli-shim\.test\.mjs$/,
  /^\.github\/workflows\/ci\.yml$/,
  /^scripts\/ci-test-plan\.mjs$/,
];
const matchesAny = (files, patterns) => files.some((file) => patterns.some((re) => re.test(file)));
const rustChanged = matchesAny(changedFiles, RUST_PATTERNS);
const launcherWindowsChanged = matchesAny(changedFiles, LAUNCHER_WINDOWS_PATTERNS);
const cliShimFloorChanged = matchesAny(changedFiles, CLI_SHIM_FLOOR_PATTERNS);

const plan = isSchedule
  ? {
    core: true,
    oracle: true,
    rust: true,
    launcher_windows: true,
    cli_shim_floor: true,
    skill_behavior: false,
  }
  : {
    core: true,
    oracle: forceDeterministic || matchesSuiteTriggers('oracle', changedFiles),
    rust: forceDeterministic || rustChanged,
    launcher_windows: forceDeterministic || launcherWindowsChanged,
    cli_shim_floor: forceDeterministic || cliShimFloorChanged,
    skill_behavior: forceOptIn || matchesSuiteTriggers('skill-behavior', changedFiles),
  };

writeGithubOutputs(plan);
printSummary(plan, changedFiles);

function getChangedFiles() {
  if (process.env.CI_CHANGED_FILES) {
    return process.env.CI_CHANGED_FILES
      .split(/\r?\n/)
      .map((file) => file.trim())
      .filter(Boolean);
  }

  const event = process.env.GITHUB_EVENT_NAME || '';
  const sha = process.env.GITHUB_SHA || 'HEAD';

  if (event === 'pull_request' && process.env.GITHUB_BASE_REF) {
    const base = `origin/${process.env.GITHUB_BASE_REF}`;
    return gitDiffNames(`${base}...${sha}`) || gitDiffNames(`${base}...HEAD`) || allChanged();
  }

  const before = process.env.GITHUB_EVENT_BEFORE;
  if (before && !/^0+$/.test(before)) {
    return gitDiffNames(`${before}..${sha}`) || allChanged();
  }

  return allChanged();
}

function allChanged() {
  return git(['ls-files']).split(/\r?\n/).filter(Boolean);
}

function gitDiffNames(range) {
  try {
    return git(['diff', '--name-only', range]).split(/\r?\n/).filter(Boolean);
  } catch {
    return null;
  }
}

function git(args) {
  return execFileSync('git', args, { encoding: 'utf-8' });
}

function writeGithubOutputs(outputs) {
  const outputPath = process.env.GITHUB_OUTPUT;
  if (!outputPath) return;
  const lines = [];
  for (const [key, value] of Object.entries(outputs)) {
    lines.push(`${key}=${value ? 'true' : 'false'}`);
  }
  fs.appendFileSync(outputPath, lines.join('\n') + '\n');
}

function printSummary(outputs, files) {
  const deterministic = DEFAULT_SUITES.map((name) => `${name}=${outputs[name]}`).join(' ');
  console.log(`Event: ${eventName || 'local'}`);
  console.log(`Changed files: ${files.length}`);
  console.log(`Deterministic suites: ${deterministic} rust=${outputs.rust}`);
  console.log(
    [
      `launcher_windows=${outputs.launcher_windows}`,
      `cli_shim_floor=${outputs.cli_shim_floor}`,
      `skill_behavior=${outputs.skill_behavior}`,
    ].join(' '),
  );
}
