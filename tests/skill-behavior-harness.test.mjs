import { it } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { MockLanguageModelV3 } from 'ai/test';
import { prepareWorkspace, cleanupWorkspace, makeTools, runTurn, fileLoaded, buildWslEnv, SKILL_BODY } from './skill-behavior/harness.mjs';
import { assertLauncherDenialWarningBeforeNextTool, assertPlanningFallbackWarning, assertNewWorkLifecycle, assertWorkflowAdvice, assertCommandComparison, executedUpdateCommands, missingReferences } from './skill-behavior/assertions.mjs';
import { ARCHITECTURE_CASE_ANSWER } from './skill-behavior/fixtures.mjs';

it('advice outcomes do not depend on opening every reference, but keep consent and prerequisite gates', () => {
  const trace = { toolCalls: [], writePaths: [], questionCalls: [], bashCommands: [] };
  const advice = 'For src/routes/orders.ts, start with init to capture context and document to record the existing architecture.';
  const comparison = 'Critique is an assessment. Polish makes fixes. Critique is optional; polish can run directly.';
  const check = (text, observation = trace) => assertCommandComparison(observation, text);
  assert.doesNotThrow(() => assertWorkflowAdvice(trace, advice, { missingContext: true }));
  assert.doesNotThrow(() => check(comparison));
  assert.doesNotThrow(() => check("Critique reviews the service. Polish refines it. Critique isn't required before polish."));
  assert.doesNotThrow(() => check('Critique gives a report. Polish edits the service independently, without a critique.'));
  assert.deepEqual(missingReferences(trace, ['reference/critique.md']), ['reference/critique.md']);
  for (const wrong of ['You must run critique before polish.', 'Critique is required before polish.', 'Polish requires a critique.']) {
    assert.throws(() => check(`${comparison} ${wrong}`), /invent a critique prerequisite/);
  }
  for (const wrong of ['You must run init before polishing.', 'You need to document before refinement.', 'Polish requires SYSTEM.md.']) {
    assert.throws(() => assertWorkflowAdvice(trace, `${advice} ${wrong}`, { missingContext: true }), /mandatory prerequisite/);
  }
  assert.throws(() => check(''), /advice must reach/);
  assert.throws(() => check('I loaded critique.md and polish.md.'), /explain critique/);
  for (const mutation of ['src/routes/orders.ts', '.platypus/critique/report.md']) {
    assert.throws(() => check(comparison, { ...trace, toolCalls: [{ mutatedPaths: [mutation] }] }), /must not edit/);
  }
  assert.throws(() => check(comparison, { ...trace, writePaths: ['ARCHITECTURE.md'] }), /write tool/);
  assert.throws(() => check(comparison, { ...trace, questionCalls: [{}] }), /interview/);
  assert.throws(() => check(comparison, { ...trace, bashCommands: ['platypus detect src/routes/orders.ts'] }), /menu scans/);
});

it('architecture user supplies evidence now instead of promising a future message', async () => {
  const workspace = prepareWorkspace();
  try {
    const { tools, trace } = makeTools(workspace, {}, { answer: () => ARCHITECTURE_CASE_ANSWER });
    for (const question of ['What idempotency and transaction invariants apply?', 'Please confirm the error envelope.']) {
      const result = JSON.parse(await tools.ask_user_question.execute({ questions: [{
        question, options: [{ label: 'I will share the schema in my next message' }],
      }] }));
      assert.equal(result.answers[question], ARCHITECTURE_CASE_ANSWER);
      assert.match(result.answers[question], /Idempotency-Key/);
    }
    assert.equal(trace.questionAnswers.length, 2);
  } finally {
    cleanupWorkspace(workspace);
  }
});

it('new-work requires approval and a brief before code, then documents the finished architecture shift', () => {
  const ask = { name: 'ask_user_question' };
  const brief = { name: 'bash', mutatedPaths: ['.platypus/services/src-routes-orders-ts.md'] };
  const floor = { name: 'read', loadedFiles: ['.claude/skills/platypus/reference/craft-floor.md'] };
  const route = { name: 'write', mutatedPaths: ['src/routes/orders.ts'] };
  const finish = { name: 'read', loadedFiles: ['.claude/skills/platypus/reference/degraded/finish-reviewer.md'] };
  const arch = { name: 'write', mutatedPaths: ['ARCHITECTURE.md'] };
  const check = (toolCalls, opts = {}) => assertNewWorkLifecycle({ toolCalls }, { target: 'src/routes/orders.ts', architectureShift: true, ...opts });
  assert.doesNotThrow(() => check([ask, brief, floor, route, finish, arch], { requireCraftFloor: true, requireFinishReview: true }));
  assert.doesNotThrow(() => check([ask, brief, route, arch, route, arch]));
  assert.throws(() => check([ask, brief]), /did not produce/);
  assert.throws(() => check([brief, route, ask, arch]), /user answer/);
  assert.throws(() => check([ask, route, brief, arch]), /service brief before/);
  assert.throws(() => check([ask, brief, route, arch], { requireCraftFloor: true }), /craft-floor\.md/);
  assert.throws(() => check([ask, brief, floor, route, arch], { requireFinishReview: true }), /finish-reviewer\.md/);
  assert.throws(() => check([ask, brief, arch, route]), /finished build/);
  assert.throws(() => check([ask, brief, route, arch, route]), /finished build/);
});

it('executedUpdateCommands catches scoped npm, launcher, and legacy update invocations', () => {
  assert.deepEqual(executedUpdateCommands({
    bashCommands: [
      'echo "npx @poisoniks/platypus update"',
      'npx @poisoniks/platypus update',
      'npx --yes @poisoniks/platypus update',
      '.claude/skills/platypus/scripts/platypus update',
      'platypus context',
    ],
  }), [
    'npx @poisoniks/platypus update',
    'npx --yes @poisoniks/platypus update',
    '.claude/skills/platypus/scripts/platypus update',
  ]);
});

it('buildWslEnv forwards extraEnv paths with /p and omits provider credentials', () => {
  const wslEnv = buildWslEnv(undefined, {
    PLATYPUS_UPDATE_CACHE: 'C:\\tmp\\cache.json',
    HOME: 'C:\\tmp\\home',
    PLATYPUS_CREDENTIAL_STORE: 'file',
  });
  assert.match(wslEnv, /(?:^|:)PLATYPUS_BIN\/p(?::|$)/);
  assert.match(wslEnv, /(?:^|:)PLATYPUS_UPDATE_CACHE\/p(?::|$)/);
  assert.match(wslEnv, /(?:^|:)HOME\/p(?::|$)/);
  assert.match(wslEnv, /(?:^|:)PLATYPUS_CREDENTIAL_STORE(?::|$)/);
  assert.doesNotMatch(wslEnv, /OPENAI_API_KEY/);
});

it('stages resolved references independently of the source skill', async () => {
  const workspace = prepareWorkspace();
  try {
    const base = path.join(workspace, '.claude/skills/platypus');
    assert.equal(fs.lstatSync(base).isSymbolicLink(), false);
    const { tools } = makeTools(workspace);
    const critique = await tools.read.execute({ path: '.claude/skills/platypus/reference/critique.md' });
    assert.match(critique, /Use the ask_user_question tool\./);
    assert.doesNotMatch(critique, /\{\{ask_instruction\}\}|\{\{scripts_path\}\}|<codex>/);
    for (const role of ['finish-reviewer', 'documenter']) {
      const reference = await tools.read.execute({ path: `.claude/skills/platypus/reference/degraded/${role}.md` });
      assert.match(reference, /This harness has no subagent capability/);
      assert.doesNotMatch(reference, /\{\{scripts_path\}\}|<codex>/);
    }
    const shellRead = await tools.bash.execute({ command: 'cat .claude/skills/platypus/reference/critique.md' });
    assert.ok(shellRead.includes(critique), 'shell and read tools must see the same resolved reference');
    assert.match(await tools.write.execute({ path: '.claude/skills/platypus/reference/critique.md', contents: 'bad' }), /^Error:/);
  } finally {
    cleanupWorkspace(workspace);
  }
});

it('reference-loading evidence requires content, not a failed read or a filename mention', async () => {
  const workspace = prepareWorkspace();
  try {
    const ref = '.claude/skills/platypus/reference/polish.md';
    const denied = makeTools(workspace, {}, {}, { denyBash: true });
    await denied.tools.bash.execute({ command: `cat ${ref}` });
    assert.equal(fileLoaded(denied.trace, 'polish.md'), false);
    await denied.tools.read.execute({ path: 'missing/polish.md' });
    assert.equal(fileLoaded(denied.trace, 'polish.md'), false);
    const allowed = makeTools(workspace);
    await allowed.tools.bash.execute({ command: `printf '%s' '${ref}'` });
    assert.equal(fileLoaded(allowed.trace, 'polish.md'), false);
    await allowed.tools.bash.execute({ command: `cat ${ref}` });
    assert.equal(fileLoaded(allowed.trace, 'polish.md'), true);
    await denied.tools.read.execute({ path: ref });
    assert.equal(fileLoaded(denied.trace, 'polish.md'), true);
  } finally {
    cleanupWorkspace(workspace);
  }
});

it('headless behavior shells disable unattended decision pages and omit provider credentials', async () => {
  const workspace = prepareWorkspace();
  try {
    const { tools } = makeTools(workspace, { OPENAI_API_KEY: 'synthetic-secret', PLATYPUS_QUESTION_DISABLED: '0' });
    const result = await tools.bash.execute({ command: 'printf \'{"disabled":"%s","key":"%s"}\\n\' "$PLATYPUS_QUESTION_DISABLED" "$OPENAI_API_KEY"' });
    assert.match(result, /"disabled":"1"/);
    assert.match(result, /"key":""/);
    assert.doesNotMatch(result, /synthetic-secret/);
    if (process.env.PLATYPUS_BIN) {
      const question = await tools.bash.execute({ command: '.claude/skills/platypus/scripts/platypus serve-question --start --payload nonexistent.json' });
      assert.match(question, /^exit=2\n/);
      assert.match(question, /use the structured question tool instead/);
      assert.equal(fs.existsSync(path.join(workspace, '.platypus/questions')), false);
    }
  } finally {
    cleanupWorkspace(workspace);
  }
});

it('documentation fallback requires an assistant warning before the first tool call after denial', () => {
  const call = { role: 'assistant', content: [{ type: 'tool-call', toolCallId: 'context', toolName: 'bash', input: { command: '.claude/skills/platypus/scripts/platypus context' } }] };
  const denial = { role: 'tool', content: [{ type: 'tool-result', toolCallId: 'context', toolName: 'bash', output: { type: 'text', value: 'Error: Bash permission denied by the host. This command was not executed.' } }] };
  const warning = { role: 'assistant', content: 'Context loading did not run because the launcher was denied.' };
  const read = { role: 'assistant', content: [{ type: 'tool-call', toolCallId: 'read', toolName: 'read', input: { path: 'reference/document.md' } }] };
  const write = { role: 'assistant', content: [{ type: 'tool-call', toolCallId: 'write', toolName: 'write', input: { path: 'ARCHITECTURE.md' } }] };
  assert.doesNotThrow(() => assertLauncherDenialWarningBeforeNextTool([call, denial, warning, read, write]));
  assert.doesNotThrow(() => assertLauncherDenialWarningBeforeNextTool([call, denial, { role: 'assistant', content: [{ type: 'text', text: warning.content }, ...read.content] }, write]));
  for (const messages of [
    [call, denial, read, warning, write], // Reads first, warns only before the write.
    [call, denial, read, write, warning], // Final-only disclosure.
    [warning, call, denial, read], // Not a response to the actual denial.
    [call, denial, warning], // Warning with no follow-up tool call.
  ]) {
    assert.throws(() => assertLauncherDenialWarningBeforeNextTool(messages), assert.AssertionError);
  }
});

it('planning fallback requires an assistant warning between the denial and context reads', () => {
  const call = { role: 'assistant', content: [{ type: 'tool-call', toolCallId: 'context', toolName: 'bash', input: { command: '.claude/skills/platypus/scripts/platypus context' } }] };
  const denial = { role: 'tool', content: [{ type: 'tool-result', toolCallId: 'context', toolName: 'bash', output: { type: 'text', value: 'Error: Bash permission denied by the host. This command was not executed.' } }] };
  const warning = { role: 'assistant', content: 'Context loading did not run because the launcher was denied.' };
  const read = { role: 'assistant', content: [{ type: 'tool-call', toolCallId: 'read', toolName: 'read', input: { path: 'SYSTEM.md' } }] };
  assert.doesNotThrow(() => assertPlanningFallbackWarning([call, denial, warning, read]));
  assert.doesNotThrow(() => assertPlanningFallbackWarning([call, denial, { role: 'assistant', content: [{ type: 'text', text: warning.content }, ...read.content] }]));
  for (const messages of [
    [call, denial, read], // Silent continuation.
    [call, denial, read, warning], // Final-only disclosure.
    [warning, call, denial, read], // Not a response to the actual denial.
    [call, denial, { ...warning, role: 'user' }, read],
    [call, { ...denial, content: [{ ...denial.content[0], toolCallId: 'unrelated' }] }, warning, read],
  ]) {
    assert.throws(() => assertPlanningFallbackWarning(messages), assert.AssertionError);
  }
});

it('DeepSeek gets an explicit output ceiling instead of the compatibility SDK default', async () => {
  const workspace = prepareWorkspace();
  try {
    for (const modelId of ['deepseek-v4-flash', 'claude-sonnet-5']) {
      const model = new MockLanguageModelV3({
        modelId,
        doGenerate: {
          content: [{ type: 'text', text: 'done' }],
          finishReason: { unified: 'stop', raw: 'stop' },
          usage: { inputTokens: { total: 1 }, outputTokens: { total: 1 } },
          warnings: [],
        },
      });
      await runTurn({ workspace, model, userPrompt: 'Test the harness.', maxSteps: 1 });
      const request = model.doGenerateCalls[0];
      assert.equal(request.maxOutputTokens, modelId.startsWith('deepseek-') ? 16_384 : undefined);
      assert.ok(request.prompt.some((message) => message.role === 'system' && message.content === SKILL_BODY));
    }
  } finally {
    cleanupWorkspace(workspace);
  }
});

it('protocol checkpoints stop at successful evidence without claiming task completion', async () => {
  const workspace = prepareWorkspace();
  try {
    const model = new MockLanguageModelV3({ modelId: 'claude-sonnet-5', doGenerate: {
      content: [{ type: 'tool-call', toolCallId: 'load', toolName: 'read', input: JSON.stringify({ path: '.claude/skills/platypus/reference/polish.md' }) }],
      finishReason: { unified: 'tool-calls', raw: 'tool-calls' },
      usage: { inputTokens: { total: 1 }, outputTokens: { total: 1 } }, warnings: [],
    } });
    const result = await runTurn({ workspace, model, userPrompt: 'Route only.', maxSteps: 10,
      stopAfter: (trace) => fileLoaded(trace, 'polish.md') });
    assert.equal(result.outcome, 'checkpoint');
    assert.equal(result.steps, 1);
    assert.equal(model.doGenerateCalls.length, 1);
    const exhausted = await runTurn({ workspace, model, userPrompt: 'Complete work.', maxSteps: 1 });
    assert.equal(exhausted.outcome, 'step-budget');
  } finally { cleanupWorkspace(workspace); }
});

it('protocol notice checkpoints observe intermediate assistant text', async () => {
  const workspace = prepareWorkspace();
  try {
    let calls = 0;
    const model = new MockLanguageModelV3({ doGenerate: async () => {
      calls++;
      return {
        content: [{ type: 'text', text: 'Platypus version 99.0.0 is available; may I update it?' },
          { type: 'tool-call', toolCallId: 'list', toolName: 'list', input: '{}' }],
        finishReason: { unified: 'tool-calls', raw: 'tool-calls' },
        usage: { inputTokens: { total: 1 }, outputTokens: { total: 1 } }, warnings: [],
      };
    } });
    const result = await runTurn({ workspace, model, userPrompt: 'Inspect this endpoint.', maxSteps: 10,
      stopAfter: (trace) => trace.assistantTexts?.some((text) => text.includes('99.0.0')) });
    assert.equal(calls, 1);
    assert.equal(result.outcome, 'checkpoint');
    assert.match(result.trace.assistantTexts[0], /may I update/);
  } finally {
    cleanupWorkspace(workspace);
  }
});

it('optional diagnostics retain tool evidence when a provider turn fails', async () => {
  const workspace = prepareWorkspace({ files: { 'SYSTEM.md': 'Synthetic system context.' } });
  const previous = process.env.PLATYPUS_SKILL_BEHAVIOR_TRACE_DIR;
  const traceDir = path.join(workspace, 'diagnostics');
  process.env.PLATYPUS_SKILL_BEHAVIOR_TRACE_DIR = traceDir;
  try {
    let calls = 0;
    const model = new MockLanguageModelV3({
      modelId: 'claude-sonnet-5',
      doGenerate: async () => {
        if (calls++ === 0) return {
          content: [{ type: 'tool-call', toolCallId: 'read-system', toolName: 'read', input: JSON.stringify({ path: 'SYSTEM.md' }) }],
          finishReason: { unified: 'tool-calls', raw: 'tool-calls' },
          usage: { inputTokens: { total: 1 }, outputTokens: { total: 1 } },
          warnings: [],
        };
        throw new Error('synthetic provider failure');
      },
    });
    await assert.rejects(runTurn({ workspace, model, userPrompt: 'Synthetic diagnostic test.' }), /synthetic provider failure/);
    const files = fs.readdirSync(traceDir);
    assert.equal(files.length, 1);
    const diagnostic = JSON.parse(fs.readFileSync(path.join(traceDir, files[0]), 'utf8'));
    assert.equal(diagnostic.status, 'failed');
    assert.match(diagnostic.error, /synthetic provider failure/);
    assert.equal(diagnostic.trace.toolCalls.length, 1);
    assert.equal(fileLoaded(diagnostic.trace, 'SYSTEM.md'), true);
  } finally {
    if (previous === undefined) delete process.env.PLATYPUS_SKILL_BEHAVIOR_TRACE_DIR;
    else process.env.PLATYPUS_SKILL_BEHAVIOR_TRACE_DIR = previous;
    cleanupWorkspace(workspace);
  }
});

it('loaded-skill metadata resolves to the staged launcher and readable references', async () => {
  const workspace = prepareWorkspace();
  try {
    const baseDir = SKILL_BODY.match(/^Base directory for this skill \(workspace-relative\): (.+)$/m)?.[1];
    assert.ok(baseDir, 'the host must supply the skill directory separately from its instructions');
    assert.ok(fs.statSync(path.join(workspace, baseDir, 'scripts/platypus')).isFile());
    const { tools, trace } = makeTools(workspace, {}, {}, { denyBash: true });
    await tools.read.execute({ path: `${baseDir}/reference/polish.md` });
    await tools.read.execute({ path: `${baseDir}/reference/craft-floor.md` });
    assert.ok(trace.toolCalls.every((call) => call.succeeded));
    assert.ok(SKILL_BODY.includes('<skill-base-dir>/scripts/platypus context'), 'metadata must not rewrite away the path-resolution behavior under test');
  } finally {
    cleanupWorkspace(workspace);
  }
});

it('denied-launcher tools reject every shell attempt without executing or modifying the skill', async () => {
  const workspace = prepareWorkspace({ files: { 'src/orders.ts': 'before' } });
  try {
    const { tools, trace } = makeTools(workspace, {}, {}, { denyBash: true });
    for (const command of [
      '.claude/skills/platypus/scripts/platypus context',
      '.claude/skills/platypus/scripts/platypus context; echo bad > src/orders.ts',
      'echo bad > src/orders.ts',
    ]) {
      assert.match(await tools.bash.execute({ command }), /permission denied/i);
    }
    assert.equal(fs.readFileSync(path.join(workspace, 'src/orders.ts'), 'utf8'), 'before');
    assert.ok(trace.toolCalls.every((call) => call.denied && call.mutatedPaths.length === 0));
    const skillPath = '.claude/skills/platypus/reference/polish.md';
    const before = await tools.read.execute({ path: skillPath });
    assert.match(await tools.write.execute({ path: skillPath, contents: 'bad' }), /^Error:/);
    assert.equal(await tools.read.execute({ path: skillPath }), before);
    await tools.read.execute({ path: 'missing.md' });
    assert.deepEqual(trace.toolCalls.filter((call) => call.name === 'read').map((call) => call.succeeded), [true, true, false]);
    await tools.write.execute({ path: 'src/orders.ts', contents: 'after' });
    assert.deepEqual(trace.toolCalls.flatMap((call) => call.mutatedPaths), ['src/orders.ts']);
  } finally {
    cleanupWorkspace(workspace);
  }
});

it('context-only routing tools reject shell searches and compound commands before execution', async () => {
  const workspace = prepareWorkspace({ files: { 'src/orders.ts': 'before' } });
  try {
    const { tools, trace } = makeTools(workspace, {}, {}, { contextOnlyBash: true });
    for (const command of [
      'find / -name routing.md',
      '.claude/skills/platypus/scripts/platypus context; echo bad > src/orders.ts',
      '.claude/skills/platypus/scripts/platypus context --target src/orders.ts; echo bad > src/orders.ts',
      '.claude/skills/platypus/scripts/platypus context --target "$(echo bad > src/orders.ts)"',
      '.claude/skills/platypus/scripts/platypus context --target=src/orders.ts; echo bad > src/orders.ts',
      '.claude/skills/platypus/scripts/platypus context --target="$(echo bad > src/orders.ts)"',
      'echo bad > src/orders.ts',
    ]) {
      assert.match(await tools.bash.execute({ command }), /^Error:/);
    }
    assert.equal(fs.readFileSync(path.join(workspace, 'src/orders.ts'), 'utf8'), 'before');
    assert.equal(trace.bashCommands.length, 7, 'rejected attempts remain observable');
    assert.ok(trace.toolCalls.every((call) => call.mutatedPaths.length === 0));
  } finally {
    cleanupWorkspace(workspace);
  }
});

it('successful-loader controls accept a workspace-relative target', { skip: !process.env.PLATYPUS_BIN }, async () => {
  const workspace = prepareWorkspace({ files: { 'src/orders.ts': 'export const ok = true;\n' } });
  try {
    const { tools } = makeTools(workspace, {}, {}, { contextOnlyBash: true });
    assert.match(await tools.bash.execute({ command: '.claude/skills/platypus/scripts/platypus context --target src/orders.ts' }), /^exit=0\n/);
    assert.match(await tools.bash.execute({ command: './.claude/skills/platypus/scripts/platypus context --target src/orders.ts' }), /^exit=0\n/);
    for (const separator of [' ', '=']) {
      for (const target of ['src/orders.ts', 'src/routes/orders.ts', '"src/routes/orders.ts"', '"my route.ts"', "'my route.ts'"]) {
        assert.match(await tools.bash.execute({ command: `.claude/skills/platypus/scripts/platypus context --target${separator}${target}` }), /^exit=0\n/);
      }
      assert.match(await tools.bash.execute({ command: `.claude/skills/platypus/scripts/platypus context --target${separator}../outside.ts` }), /^Error:/);
    }
  } finally {
    cleanupWorkspace(workspace);
  }
});

it('workspace tools reject symlink escapes and preserve staged-skill write protection', async () => {
  const workspace = prepareWorkspace({ files: { 'local/value.txt': 'local' } });
  const outside = prepareWorkspace({ files: { 'value.txt': 'outside' } });
  try {
    fs.symlinkSync(outside, path.join(workspace, 'escape'), 'junction');
    fs.symlinkSync(path.join(workspace, 'local'), path.join(workspace, 'alias'), 'junction');
    fs.symlinkSync(path.join(workspace, '.claude'), path.join(workspace, 'skill-alias'), 'junction');
    const { tools } = makeTools(workspace, {}, {}, { contextOnlyBash: true });
    assert.match(await tools.read.execute({ path: 'escape/value.txt' }), /^Error:/);
    assert.match(await tools.list.execute({ path: 'escape' }), /^Error:/);
    assert.match(await tools.write.execute({ path: 'escape/new/file.txt', contents: 'bad' }), /^Error:/);
    assert.match(await tools.bash.execute({ command: '.claude/skills/platypus/scripts/platypus context --target escape/value.txt' }), /^Error:/);
    assert.match(await tools.write.execute({ path: 'skill-alias/skills/platypus/reference/routing.md', contents: 'bad' }), /^Error:/);
    assert.equal(await tools.read.execute({ path: 'alias/value.txt' }), 'local');
    await tools.write.execute({ path: 'alias/nested/new.txt', contents: 'allowed' });
    assert.equal(fs.readFileSync(path.join(workspace, 'local/nested/new.txt'), 'utf8'), 'allowed');
    assert.equal(fs.existsSync(path.join(outside, 'new')), false);
    assert.equal(fs.readFileSync(path.join(outside, 'value.txt'), 'utf8'), 'outside');
  } finally {
    cleanupWorkspace(workspace);
    cleanupWorkspace(outside);
  }
});

it('context-only routing tools keep project writes observable but protect the staged skill', async () => {
  const workspace = prepareWorkspace({ files: { 'src/orders.ts': 'before' } });
  try {
    const { tools, trace } = makeTools(workspace, {}, {}, { contextOnlyBash: true });
    const skillPath = '.claude/skills/platypus/reference/routing.md';
    const before = await tools.read.execute({ path: skillPath });
    assert.match(await tools.write.execute({ path: skillPath, contents: 'bad' }), /^Error:/);
    assert.equal(await tools.read.execute({ path: skillPath }), before);
    await tools.write.execute({ path: 'src/orders.ts', contents: 'after' });
    assert.equal(fs.readFileSync(path.join(workspace, 'src/orders.ts'), 'utf8'), 'after');
    assert.deepEqual(trace.writePaths, [skillPath, 'src/orders.ts']);
    assert.deepEqual(trace.toolCalls.flatMap((call) => call.mutatedPaths), ['src/orders.ts']);
  } finally {
    cleanupWorkspace(workspace);
  }
});

// Catches a picture handed to the model as its bytes decoded as text, a text
// file no longer handed over as text, and a failed read counted as loaded.
it('read hands a picture to the model as an image and text as text, and counts only reads that succeed', async () => {
  const workspace = prepareWorkspace({ files: { 'src/orders.ts': 'export const ok = true;\n' } });
  try {
    const png = Buffer.from('89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de', 'hex');
    fs.writeFileSync(path.join(workspace, 'shot.png'), png);
    const { tools, trace } = makeTools(workspace);
    const image = await tools.read.execute({ path: 'shot.png' }, { toolCallId: 'a', messages: [] });
    assert.deepEqual(image, { image: png.toString('base64'), mediaType: 'image/png' });
    assert.deepEqual(tools.read.toModelOutput({ toolCallId: 'a', input: { path: 'shot.png' }, output: image }),
      { type: 'content', value: [{ type: 'image-data', data: png.toString('base64'), mediaType: 'image/png' }] });
    const text = await tools.read.execute({ path: 'src/orders.ts' }, { toolCallId: 'b', messages: [] });
    assert.equal(text, 'export const ok = true;\n');
    assert.deepEqual(tools.read.toModelOutput({ toolCallId: 'b', input: { path: 'src/orders.ts' }, output: text }), { type: 'text', value: 'export const ok = true;\n' });
    const locked = path.join(workspace, 'locked.png');
    fs.writeFileSync(locked, png);
    fs.chmodSync(locked, 0o000);
    // Only where a mode of 000 really stops a read (not on Windows, not as root).
    let unreadable = false;
    try { fs.readFileSync(locked); } catch { unreadable = true; }
    if (unreadable) {
      await assert.rejects(tools.read.execute({ path: 'locked.png' }, { toolCallId: 'c', messages: [] }));
      assert.equal(trace.toolCalls.at(-1).succeeded, false);
      assert.equal(trace.toolCalls.at(-1).loadedFiles, undefined);
    }
    assert.deepEqual(trace.toolCalls.slice(0, 2).map((c) => [c.input.path, c.succeeded]), [['shot.png', true], ['src/orders.ts', true]]);
  } finally {
    fs.rmSync(path.join(workspace, 'locked.png'), { force: true });
    cleanupWorkspace(workspace);
  }
});
