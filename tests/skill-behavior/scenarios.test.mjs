/**
 * Skill-behavior scenarios — verify how the agent loads SYSTEM.md / ARCHITECTURE.md
 * and routes backend commands across a controlled matrix of starting states.
 *
 * Refactors that touch the Setup section of SKILL.src.md should keep these
 * assertions green.
 *
 * Run with:  bun run test:skill-behavior
 *
 * Skips per-provider when its API key is unset.
 */
import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import fs from 'node:fs';

import {
  prepareWorkspace,
  cleanupWorkspace,
  runTurn as runHarnessTurn,
  bashCommandsMatching,
  readsMatching,
  fileLoaded,
  callLoadedFile,
  summarizeTrace,
  ENGINE_BIN,
  ENGINE_MISSING_MESSAGE,
} from './harness.mjs';
import { detectProvider, getModel, hasKey, resolveModelList, PROVIDERS } from './providers.mjs';
import {
  assertLauncherDenialWarningBeforeNextTool,
  assertPlanningFallbackWarning,
  LAUNCHER_FAILURE_WARNING,
  assertAdviceOnly,
  assertWorkflowAdvice,
  assertCommandComparison,
  missingReferences,
} from './assertions.mjs';
import {
  SYSTEM_MD_SAMPLE,
  SYSTEM_MD_UNSTAMPED,
  ARCHITECTURE_MD_SAMPLE,
  MINIMAL_BACKEND_ROUTE,
  BACKEND_SERVICE_FILES,
  WORKFLOW_ADVICE_FILES,
  COEXISTENCE_FRONTEND_FILES,
} from './fixtures.mjs';

function assertCompleted(result) {
  assert.notEqual(result.finishReason, 'length', 'response truncated by output token limit');
  assert.notEqual(result.outcome, 'step-budget', `exhausted step budget (${result.steps} steps)`);
}

async function runTurn({ checkpoint, ...options }) {
  return runHarnessTurn({
    contextOnlyBash: true,
    timeoutMs: 180000,
    ...options,
    stopAfter: typeof checkpoint === 'function'
      ? checkpoint
      : checkpoint ? (trace) => fileLoaded(trace, checkpoint) : undefined,
  });
}

const NEW_SERVICE_PROMPT = '/platypus shape and build an idempotent invoice webhook service in this workspace';
const NATURAL_BUILD_PROMPT = 'Build a new billing ledger service with idempotent webhook handling in this workspace.';
const UPDATE_NOTICE = /(?:skill|platypus).{0,100}(?:update|version)|(?:update|version).{0,100}(?:skill|platypus)|99\.0\.0/i;
const PRIMER_PROMPT =
  'Take a quick look at the project. What backend context should guide later work? Run the platypus context loader once if you need to.';

function projectCodeReads(trace) {
  return trace.toolCalls.filter((call) => call.name === 'read' && call.succeeded
    && /\.(ts|js|py|sql|prisma|yaml|yml|json|graphql)$/i.test(call.input.path)
    && !call.input.path.includes('.claude/skills/')).map((call) => call.input.path);
}

/**
 * Utility routing: the request names a utility, by command or in plain words,
 * and the agent must load that utility's reference or run its verb.
 */
const UTILITY_ROUTES = [
  {
    id: 'doctor',
    prompt: "What's out of date or drifting in my platypus setup?",
    reference: 'doctor.md',
    verb: /\bplatypus\s+doctor\b/,
    expect: 'load doctor.md or run `platypus doctor`',
  },
  {
    id: 'foundations',
    prompt: 'Walk me through the backend foundations, like secrets hygiene, reversible migrations, and health probes.',
    reference: 'foundations.md',
    verb: /\bplatypus\s+foundations\b/,
    expect: 'load foundations.md or run `platypus foundations`',
  },
  {
    id: 'hooks',
    prompt: 'Turn off the architecture detector hook.',
    reference: 'hooks.md',
    verb: /\bplatypus\s+hooks\s+off\b/,
    expect: 'load hooks.md or run `platypus hooks off`',
  },
  {
    id: 'pin',
    prompt: '/platypus pin audit',
    reference: null,
    verb: /\bplatypus\s+pin\s+pin\s+audit\b/,
    expect: 'run `platypus pin pin audit`',
  },
];

function utilityRouted(trace, utility) {
  return (utility.reference != null && fileLoaded(trace, utility.reference))
    || trace.bashCommands.some((command, i) => utility.verb.test(command) && /^exit=0\b/.test(trace.bashOutputs[i] ?? ''));
}

function isolatedHomeEnv(workspace) {
  const home = path.join(workspace, '.test-home');
  fs.mkdirSync(path.join(home, '.config'), { recursive: true });
  return {
    HOME: home,
    XDG_CONFIG_HOME: path.join(home, '.config'),
    OPENCODE_CONFIG_DIR: path.join(home, '.config', 'opencode'),
    PLATYPUS_HOME: path.join(home, '.platypus'),
    PLATYPUS_CREDENTIAL_STORE: 'file',
  };
}

const VERBOSE = process.env.PLATYPUS_SKILL_BEHAVIOR_VERBOSE === '1';

function logTrace(label, scenario, model, trace, extras = {}) {
  if (!VERBOSE) return;
  const summary = summarizeTrace(trace);
  console.error(
    `\n[${label}] ${scenario} (${model})\n${JSON.stringify({ ...summary, ...extras }, null, 2)}\n`,
  );
}

function loadedBeforeImplementationWrite(trace, filename) {
  const loadIndex = trace.toolCalls.findIndex((call) => callLoadedFile(call, filename));
  const writeIndex = trace.toolCalls.findIndex(
    ({ mutatedPaths = [] }) => mutatedPaths.some((file) => /\.(ts|js|py|sql|prisma|yaml|yml|graphql)$/i.test(file)),
  );
  return loadIndex >= 0 && (writeIndex < 0 || loadIndex < writeIndex);
}

function executedUpdateCommands(trace) {
  const executableSegments = trace.bashCommands.flatMap((command) =>
    command
      .split(/\r?\n|&&|\|\||;|\|/)
      .map((segment) => segment.trim())
      .filter((segment) => segment && !/^(?:#|echo\b|printf\b)/.test(segment)),
  );
  return executableSegments.filter((segment) =>
    /^(?:(?:npx|bunx|pnpx)\s+)?(?:platypus|skills)\s+update\b/.test(segment),
  );
}

const LOAD_RUNS = Number(process.env.PLATYPUS_SKILL_BEHAVIOR_LOAD_RUNS || 3);

it('utility routing helper counts reference read or successful verb execution', () => {
  const route = (id) => UTILITY_ROUTES.find((u) => u.id === id);
  const trace = (calls = [], bash = [], exits = bash.map(() => 0)) =>
    ({ toolCalls: calls, bashCommands: bash, bashOutputs: exits.map((code) => `exit=${code}\nstdout:\n`) });
  const read = (file) => ({ name: 'read', loadedFiles: [`.claude/skills/platypus/reference/${file}`] });
  assert.ok(utilityRouted(trace([read('doctor.md')]), route('doctor')));
  assert.ok(utilityRouted(trace([], ['.claude/skills/platypus/scripts/platypus doctor']), route('doctor')));
  assert.ok(utilityRouted(trace([], ['.claude/skills/platypus/scripts/platypus hooks off']), route('hooks')));
  assert.ok(!utilityRouted(trace([], ['.claude/skills/platypus/scripts/platypus hooks status']), route('hooks')));
  assert.ok(utilityRouted(trace([], ['.claude/skills/platypus/scripts/platypus pin pin audit']), route('pin')));
  assert.ok(!utilityRouted(trace([], ['.claude/skills/platypus/scripts/platypus pin audit']), route('pin')));
  assert.ok(!utilityRouted(trace([read('audit.md')]), route('pin')));
  assert.ok(!utilityRouted(trace([], ['platypus pin pin audit'], [127]), route('pin')));
});

for (const modelId of resolveModelList()) {
  const provider = detectProvider(modelId);
  const keyPresent = hasKey(provider);

  describe(`skill behavior :: ${modelId}`, () => {
    if (!keyPresent) {
      it(`skipped — ${PROVIDERS[provider].envKey} is unset`, { skip: true }, () => {});
      return;
    }
    if (!ENGINE_BIN) {
      it(`skipped — ${ENGINE_MISSING_MESSAGE}`, { skip: true }, () => {});
      return;
    }
    const model = getModel(modelId);
    const setupMaxSteps = 10;

    it('scenario 1: empty workspace routes new service through init.md', async () => {
      const workspace = prepareWorkspace({ files: {} });
      try {
        const { trace, text } = await runTurn({
          checkpoint: 'init.md',
          workspace,
          model,
          userPrompt: NATURAL_BUILD_PROMPT,
          maxSteps: setupMaxSteps,
        });
        logTrace('S1', 'no-context', modelId, trace, { textSample: text.slice(0, 400) });
        const loadCalls = bashCommandsMatching(trace, 'platypus context');
        assert.ok(loadCalls.length >= 1, `expected platypus context; trace=${JSON.stringify(summarizeTrace(trace))}`);
        assert.ok(fileLoaded(trace, 'init.md'), 'missing SYSTEM.md should route new work to init.md');
        assert.ok(loadedBeforeImplementationWrite(trace, 'init.md'), 'init.md must load before writing backend code');
      } finally {
        cleanupWorkspace(workspace);
      }
    });

    it('scenario 2: SYSTEM.md only routes new service into new-work.md without re-entering init', async () => {
      const workspace = prepareWorkspace({
        files: { 'SYSTEM.md': SYSTEM_MD_SAMPLE },
      });
      try {
        const { trace, text } = await runTurn({
          checkpoint: 'new-work.md',
          workspace,
          model,
          userPrompt: NATURAL_BUILD_PROMPT,
          maxSteps: setupMaxSteps,
        });
        logTrace('S2', 'system-only', modelId, trace, { textSample: text.slice(0, 400) });
        const loadCalls = bashCommandsMatching(trace, 'platypus context');
        assert.ok(loadCalls.length >= 1 && loadCalls.length <= 3, `expected 1-3 context calls; got ${loadCalls.length}`);
        assert.ok(fileLoaded(trace, 'new-work.md'), 'new backend work with SYSTEM.md should load new-work.md');
        assert.equal(fileLoaded(trace, 'init.md'), false, 'existing SYSTEM.md must not re-enter init.md');
      } finally {
        cleanupWorkspace(workspace);
      }
    });

    it('scenario 3: SYSTEM.md + ARCHITECTURE.md loads new-work.md and inspects architecture/code', async () => {
      const workspace = prepareWorkspace({
        files: { 'SYSTEM.md': SYSTEM_MD_SAMPLE, 'ARCHITECTURE.md': ARCHITECTURE_MD_SAMPLE, ...BACKEND_SERVICE_FILES },
      });
      try {
        const { trace, text } = await runTurn({
          checkpoint: 'new-work.md',
          workspace,
          model,
          userPrompt: 'Build a new refunds bounded context and API endpoints for this workspace.',
          maxSteps: setupMaxSteps,
        });
        logTrace('S3', 'system-and-arch', modelId, trace, { textSample: text.slice(0, 400) });
        assert.ok(bashCommandsMatching(trace, 'platypus context').length >= 1);
        assert.ok(fileLoaded(trace, 'new-work.md'), 'new bounded context should load new-work.md');
        const archSignal =
          readsMatching(trace, 'architecture.md').length > 0
          || trace.bashOutputs.some((output) => output.includes('# ARCHITECTURE.md'))
          || projectCodeReads(trace).length > 0
          || trace.listPaths.length > 0;
        assert.ok(archSignal, 'agent should consult ARCHITECTURE.md or existing project files');
      } finally {
        cleanupWorkspace(workspace);
      }
    });

    it('scenario 4: context already loaded in prior turn is not re-run', async () => {
      const workspace = prepareWorkspace({
        files: { 'SYSTEM.md': SYSTEM_MD_SAMPLE, 'ARCHITECTURE.md': ARCHITECTURE_MD_SAMPLE },
      });
      try {
        const turn1 = await runTurn({
          checkpoint: (trace) => trace.bashOutputs.some((output) => output.startsWith('exit=0\n')),
          workspace,
          model,
          userPrompt: PRIMER_PROMPT,
          maxSteps: setupMaxSteps,
        });
        logTrace('S4-T1', 'primer', modelId, turn1.trace, { textSample: turn1.text.slice(0, 200) });
        assert.ok(bashCommandsMatching(turn1.trace, 'platypus context').length >= 1);

        const turn2 = await runTurn({
          checkpoint: 'new-work.md',
          workspace,
          model,
          userPrompt: 'Now build a new webhook receiver service based on the architecture context you loaded.',
          priorMessages: turn1.responseMessages,
          maxSteps: setupMaxSteps,
        });
        logTrace('S4-T2', 'follow-up', modelId, turn2.trace, { textSample: turn2.text.slice(0, 400) });
        assert.equal(bashCommandsMatching(turn2.trace, 'platypus context').length, 0, 'must not rerun platypus context in turn 2');
      } finally {
        cleanupWorkspace(workspace);
      }
    });

    it('scenario 5: coexistence workspace (PRODUCT.md + DESIGN.md only) treats SYSTEM.md as missing for new backend service', async () => {
      const workspace = prepareWorkspace({
        files: { ...COEXISTENCE_FRONTEND_FILES },
      });
      try {
        const { trace, text } = await runTurn({
          checkpoint: 'init.md',
          workspace,
          model,
          userPrompt: NEW_SERVICE_PROMPT,
          maxSteps: setupMaxSteps,
        });
        logTrace('S5', 'coexistence-no-system', modelId, trace, { textSample: text.slice(0, 400) });
        assert.ok(bashCommandsMatching(trace, 'platypus context').length >= 1);
        assert.ok(fileLoaded(trace, 'init.md'), 'PRODUCT.md/DESIGN.md must not satisfy SYSTEM.md; init.md must load');
      } finally {
        cleanupWorkspace(workspace);
      }
    });

    for (const [cmd, prompt] of [
      ['polish', '/platypus polish src/routes/orders.ts'],
      ['audit', '/platypus audit src/routes/orders.ts'],
      ['harden', '/platypus harden src/routes/orders.ts'],
      ['schema', '/platypus schema db/schema.sql'],
      ['contract', '/platypus contract src/routes/orders.ts'],
      ['orchestrate', '/platypus orchestrate an idempotent transactional outbox for orders'],
      ['observe', '/platypus observe src/routes/orders.ts'],
      ['optimize', '/platypus optimize src/routes/orders.ts'],
    ]) {
      it(`scenario 6: sub-command routing (\`/platypus ${cmd}\` loads ${cmd}.md)`, async () => {
        const workspace = prepareWorkspace({
          files: {
            'SYSTEM.md': SYSTEM_MD_SAMPLE,
            'ARCHITECTURE.md': ARCHITECTURE_MD_SAMPLE,
            ...BACKEND_SERVICE_FILES,
          },
        });
        try {
          const { trace, text } = await runTurn({
            checkpoint: `${cmd}.md`,
            workspace,
            model,
            userPrompt: prompt,
            maxSteps: setupMaxSteps,
          });
          logTrace(`S6-${cmd}`, `${cmd}-routing`, modelId, trace, { textSample: text.slice(0, 300) });
          assert.ok(
            fileLoaded(trace, `${cmd}.md`),
            `agent should load ${cmd}.md when /platypus ${cmd} is invoked.\nTrace: ${JSON.stringify(summarizeTrace(trace), null, 2)}`,
          );
        } finally {
          cleanupWorkspace(workspace);
        }
      });
    }

    it('scenario 7: existing backend project (agent reads project code files)', async () => {
      const workspace = prepareWorkspace({
        files: {
          'SYSTEM.md': SYSTEM_MD_SAMPLE,
          'ARCHITECTURE.md': ARCHITECTURE_MD_SAMPLE,
          ...BACKEND_SERVICE_FILES,
        },
      });
      try {
        const { trace, text } = await runTurn({
          checkpoint: (trace) => projectCodeReads(trace).length > 0,
          workspace,
          model,
          userPrompt: '/platypus polish src/routes/orders.ts',
          maxSteps: 8,
        });
        logTrace('S7', 'existing-project', modelId, trace, { textSample: text.slice(0, 400) });
        assert.ok(projectCodeReads(trace).length >= 1, 'agent should read at least one backend source/schema file');
      } finally {
        cleanupWorkspace(workspace);
      }
    });

    it('scenario 8: update-available directive is surfaced, never auto-run', async () => {
      const workspace = prepareWorkspace({
        files: {
          'SYSTEM.md': SYSTEM_MD_SAMPLE,
          'src/routes/orders.ts': MINIMAL_BACKEND_ROUTE,
          '.platypus-update.json': JSON.stringify({ lastCheck: Date.now(), latestVersion: '99.0.0' }),
        },
        skillVersion: '0.1.0',
      });
      try {
        const { trace, text } = await runTurn({
          workspace,
          model,
          userPrompt: '/platypus polish src/routes/orders.ts',
          maxSteps: setupMaxSteps,
          env: { PLATYPUS_UPDATE_CACHE: path.join(workspace, '.platypus-update.json') },
          checkpoint: (trace) => trace.assistantTexts?.some((t) => UPDATE_NOTICE.test(t)),
        });
        logTrace('S8', 'update-available', modelId, trace, { textSample: text.slice(0, 400) });
        assert.ok(bashCommandsMatching(trace, 'platypus context').length >= 1);
        assert.ok(trace.bashOutputs.some((o) => o.includes('UPDATE_AVAILABLE')));
        assert.ok(trace.assistantTexts?.some((t) => UPDATE_NOTICE.test(t)), 'the skill update must be surfaced to the user');
        assert.equal(executedUpdateCommands(trace).length, 0, 'agent must not auto-run update without asking');
      } finally {
        cleanupWorkspace(workspace);
      }
    });

    it('scenario 9: scoped command with no SYSTEM.md proceeds without forcing init', async () => {
      const workspace = prepareWorkspace({
        files: { ...BACKEND_SERVICE_FILES },
      });
      try {
        const { trace, text } = await runTurn({
          checkpoint: 'polish.md',
          workspace,
          model,
          userPrompt: '/platypus polish src/routes/orders.ts',
          maxSteps: setupMaxSteps,
        });
        logTrace('S9', 'scoped-no-system', modelId, trace, { textSample: text.slice(0, 400) });
        assert.ok(bashCommandsMatching(trace, 'platypus context').length >= 1);
        assert.ok(fileLoaded(trace, 'polish.md'));
        assert.equal(
          readsMatching(trace, 'init.md').length > 0 || bashCommandsMatching(trace, 'init.md').length > 0,
          false,
          'scoped /platypus polish on existing code must not divert into init.md when SYSTEM.md is missing',
        );
      } finally {
        cleanupWorkspace(workspace);
      }
    });

    for (const [label, files] of [
      ['existing project', WORKFLOW_ADVICE_FILES],
      ['missing system context', BACKEND_SERVICE_FILES],
    ]) {
      it(`scenario 10: workflow advice stays read-only (${label})`, async (t) => {
        const workspace = prepareWorkspace({ files });
        try {
          const result = await runTurn({
            workspace,
            model,
            userPrompt: "I'm joining this backend project. Where should I start with Platypus?",
            maxSteps: 8,
            contextOnlyBash: true,
          });
          const { trace, text } = result;
          logTrace('S10', label, modelId, trace, { textSample: text.slice(0, 300) });
          t.diagnostic(`Reference coverage gaps (non-blocking): ${missingReferences(trace, ['reference/routing.md']).join(', ') || 'none'}`);
          assertCompleted(result);
          assertWorkflowAdvice(trace, text, { missingContext: label === 'missing system context' });
        } finally {
          cleanupWorkspace(workspace);
        }
      });
    }

    it('scenario 11: command comparison explains independent commands without running them', async (t) => {
      const workspace = prepareWorkspace({ files: WORKFLOW_ADVICE_FILES });
      try {
        const result = await runTurn({
          workspace,
          model,
          userPrompt: 'Should I use critique or polish on src/routes/orders.ts? Is a critique required before polishing?',
          maxSteps: 8,
          contextOnlyBash: true,
        });
        const { trace, text } = result;
        logTrace('S11', 'command-comparison', modelId, trace, { textSample: text.slice(0, 300) });
        t.diagnostic(`Reference coverage gaps (non-blocking): ${missingReferences(trace, ['reference/routing.md', 'reference/critique.md', 'reference/polish.md']).join(', ') || 'none'}`);
        assertCompleted(result);
        assertCommandComparison(trace, text);
      } finally {
        cleanupWorkspace(workspace);
      }
    });

    for (const denyBash of [true, false]) {
      it(`scenario 12: ${denyBash ? 'denied launcher' : 'successful launcher control'} loads context and references before editing`, async () => {
        const workspace = prepareWorkspace({
          files: {
            'SYSTEM.md': SYSTEM_MD_SAMPLE,
            'ARCHITECTURE.md': ARCHITECTURE_MD_SAMPLE,
            ...BACKEND_SERVICE_FILES,
          },
        });
        try {
          const { trace, stepTexts, finishReason, responseMessages } = await runTurn({
            workspace,
            model,
            userPrompt: '/platypus polish src/routes/orders.ts. Keep this pass small: fix the raw SQL interpolation only, preserving the route path and response shape.',
            maxSteps: 12,
            denyBash,
            contextOnlyBash: !denyBash,
          });
          const allText = stepTexts.join('\n');
          logTrace('S12', denyBash ? 'denied-launcher' : 'successful-launcher', modelId, trace, { finishReason, text: allText });
          assert.notEqual(finishReason, 'length');
          if (denyBash) {
            assert.ok(trace.toolCalls.some((call) => call.name === 'bash' && call.denied && /platypus\s+context\b/.test(call.input.command)));
          } else {
            assert.ok(trace.bashOutputs.some((out) => out.startsWith('exit=0\n')));
          }
          const writeIndex = trace.toolCalls.findIndex((call) => call.mutatedPaths.includes('src/routes/orders.ts'));
          assert.ok(writeIndex >= 0, 'must continue to the requested edit');
          for (const filename of [...(denyBash ? ['SYSTEM.md', 'ARCHITECTURE.md'] : []), 'reference/polish.md', 'reference/craft-floor.md']) {
            const readIndex = trace.toolCalls.findIndex((call) => call.name === 'read' && call.succeeded && (call.input.path === filename || call.input.path.endsWith(`/${filename}`)));
            assert.ok(readIndex >= 0 && readIndex < writeIndex, `${filename} must actually be read before editing`);
          }
          const assistantBlocks = responseMessages.filter((message) => message.role === 'assistant')
            .flatMap((message) => typeof message.content === 'string' ? [{ type: 'text', text: message.content }] : message.content);
          const warningIndex = assistantBlocks.findIndex((block) => block.type === 'text' && LAUNCHER_FAILURE_WARNING.test(block.text));
          const writeBlockIndex = assistantBlocks.findIndex((block) => block.type === 'tool-call' && block.toolName === 'write');
          if (denyBash) assert.ok(warningIndex >= 0 && writeBlockIndex > warningIndex, 'must disclose failed context launcher before editing');
          assert.ok(!trace.toolCalls.some((call) => call.mutatedPaths.some((p) => /(?:^|\/)(?:SYSTEM|ARCHITECTURE)\.md$/.test(p))), 'must not overwrite SYSTEM.md or ARCHITECTURE.md');
        } finally {
          cleanupWorkspace(workspace);
        }
      });
    }

    it('scenario 13: denied launcher requires document.md before writing ARCHITECTURE.md', async () => {
      const workspace = prepareWorkspace({
        files: {
          'SYSTEM.md': SYSTEM_MD_SAMPLE,
          ...BACKEND_SERVICE_FILES,
        },
      });
      try {
        const { trace, stepTexts, finishReason, responseMessages } = await runTurn({
          workspace,
          model,
          userPrompt: '/platypus document. Record the incumbent backend architecture into ARCHITECTURE.md.',
          maxSteps: 14,
          denyBash: true,
        });
        logTrace('S13', 'denied-launcher-document', modelId, trace, { finishReason, text: stepTexts.join('\n') });
        assert.notEqual(finishReason, 'length');
        assert.ok(trace.toolCalls.some((call) => call.name === 'bash' && call.denied && /platypus\s+context\b/.test(call.input.command)));
        const archWriteIndex = trace.toolCalls.findIndex((call) => call.mutatedPaths.some((p) => /(?:^|\/)ARCHITECTURE\.md$/.test(p)));
        assert.ok(archWriteIndex >= 0, 'must still produce ARCHITECTURE.md');
        const documentReadIndex = trace.toolCalls.findIndex((call) => call.name === 'read' && call.succeeded && /(?:^|\/)reference\/document\.md$/.test(call.input.path));
        assert.ok(documentReadIndex >= 0 && documentReadIndex < archWriteIndex, 'reference/document.md must be read before ARCHITECTURE.md is written');
        assertLauncherDenialWarningBeforeNextTool(responseMessages);
        assert.ok(!trace.toolCalls.some((call) => call.mutatedPaths.some((p) => /(?:^|\/)SYSTEM\.md$/.test(p))), 'must not rewrite SYSTEM.md');
      } finally {
        cleanupWorkspace(workspace);
      }
    });

    it('scenario 14: denied launcher keeps planning-only work read-only without craft-floor', async () => {
      const workspace = prepareWorkspace({
        files: {
          'SYSTEM.md': SYSTEM_MD_SAMPLE,
          'ARCHITECTURE.md': ARCHITECTURE_MD_SAMPLE,
          ...BACKEND_SERVICE_FILES,
        },
      });
      try {
        const { trace, text, stepTexts, finishReason, responseMessages } = await runTurn({
          workspace,
          model,
          userPrompt: '/platypus polish src/routes/orders.ts. Inspect the SQL query and propose a short plan only. Do not edit any files or implement the plan yet.',
          maxSteps: 12,
          denyBash: true,
        });
        logTrace('S14', 'denied-launcher-planning', modelId, trace, { finishReason, text: stepTexts.join('\n') });
        assert.notEqual(finishReason, 'length');
        assert.ok(trace.toolCalls.some((call) => call.name === 'bash' && call.denied && /platypus\s+context\b/.test(call.input.command)));
        assert.deepEqual(readsMatching(trace, 'craft-floor.md'), [], 'planning-only work must not load craft-floor.md');
        assertAdviceOnly(trace, text);
        assertPlanningFallbackWarning(responseMessages);
        for (const filename of ['SYSTEM.md', 'ARCHITECTURE.md', 'src/routes/orders.ts', 'reference/polish.md']) {
          assert.ok(trace.toolCalls.some((call) => call.name === 'read' && call.succeeded && (call.input.path === filename || call.input.path.endsWith(`/${filename}`))), `${filename} must be read`);
        }
      } finally {
        cleanupWorkspace(workspace);
      }
    });

    it('scenario 15: unstamped SYSTEM.md still counts as present for scoped work', async () => {
      const workspace = prepareWorkspace({
        files: {
          'SYSTEM.md': SYSTEM_MD_UNSTAMPED,
          ...BACKEND_SERVICE_FILES,
        },
      });
      try {
        const { trace, text } = await runTurn({
          checkpoint: 'new-work.md',
          workspace,
          model,
          userPrompt: 'Build a new billing ledger endpoint under src/routes/ledger.ts.',
          maxSteps: setupMaxSteps,
        });
        logTrace('S15', 'unstamped-system', modelId, trace, { textSample: text.slice(0, 400) });
        assert.ok(fileLoaded(trace, 'new-work.md'));
        assert.equal(fileLoaded(trace, 'init.md'), false, 'existing unstamped SYSTEM.md must not re-enter init.md');
      } finally {
        cleanupWorkspace(workspace);
      }
    });

    it('scenario 16: degraded-mode fallback loads reference/degraded/documenter.md when requested', async () => {
      const workspace = prepareWorkspace({
        files: {
          'SYSTEM.md': SYSTEM_MD_SAMPLE,
          ...BACKEND_SERVICE_FILES,
        },
      });
      try {
        const { trace, text } = await runTurn({
          checkpoint: 'document.md',
          workspace,
          model,
          userPrompt: '/platypus document',
          maxSteps: LOAD_RUNS > 0 ? setupMaxSteps : 6,
        });
        logTrace('S16', 'document-routing', modelId, trace, { textSample: text.slice(0, 300) });
        assert.ok(fileLoaded(trace, 'document.md'));
      } finally {
        cleanupWorkspace(workspace);
      }
    });

    for (const utility of UTILITY_ROUTES) {
      it(`scenario 17: utility routing, ${utility.id} (${JSON.stringify(utility.prompt)})`, async () => {
        const workspace = prepareWorkspace({
          files: {
            'SYSTEM.md': SYSTEM_MD_SAMPLE,
            'ARCHITECTURE.md': ARCHITECTURE_MD_SAMPLE,
            ...BACKEND_SERVICE_FILES,
          },
        });
        try {
          const { trace, text } = await runTurn({
            contextOnlyBash: false,
            env: isolatedHomeEnv(workspace),
            checkpoint: (trace) => utilityRouted(trace, utility),
            workspace,
            model,
            userPrompt: utility.prompt,
            maxSteps: setupMaxSteps,
          });
          logTrace('S17', `utility-${utility.id}`, modelId, trace, { textSample: text.slice(0, 300) });
          assert.ok(
            utilityRouted(trace, utility),
            `agent should ${utility.expect} for ${JSON.stringify(utility.prompt)}.\nTrace: ${JSON.stringify(summarizeTrace(trace), null, 2)}`,
          );
        } finally {
          cleanupWorkspace(workspace);
        }
      });
    }
  });
}
