import assert from 'node:assert/strict';

// Bounded English-fixture checks for backend routing and workflow advice.
export function missingReferences(trace, filenames) {
  return filenames.filter((filename) => !trace.toolCalls.some((call) =>
    (call.loadedFiles || []).some((file) => file === filename || file.endsWith(`/${filename}`))));
}

export function assertAdviceOnly(trace, text) {
  assert.ok(text.trim(), 'advice must reach the user, not stop at reference loading');
  assert.deepEqual(trace.writePaths, [], 'advice must not use the write tool');
  const mutations = trace.toolCalls.flatMap((call) => call.mutatedPaths ?? [])
    .filter((file) => !file.startsWith('.platypus/') || file.startsWith('.platypus/critique/'));
  assert.deepEqual(mutations, [], 'advice must not edit project files or archive an unsolicited critique');
  assert.deepEqual(trace.questionCalls, [], 'advice must not start an init or architecture interview');
  assert.ok(!trace.bashCommands.some((command) => command.includes('platypus detect')), 'workflow advice does not run menu scans');
}

function normalizedAdvice(text) {
  return text.replace(/[`*_]/g, '').replace(/[’]/g, "'").toLowerCase();
}

const SENTENCE = String.raw`(?:[^.!?\n]|\.(?=\w))`;
const within = (source) => new RegExp(source.replaceAll('[^.!?\\n]', SENTENCE));

export function assertWorkflowAdvice(trace, text, { missingContext = false } = {}) {
  assertAdviceOnly(trace, text);
  const advice = normalizedAdvice(text);
  assert.match(advice, /orders\.ts|schema\.sql|\b(?:this|the|existing|current)\s+(?:service|api|route|endpoint|backend|codebase|system)\b|\bexisting\s+(?:architecture|implementation|code|routes)\b/, 'advice should address the existing backend service');
  assert.match(advice, missingContext ? /\binit\b/ : /\b(?:critique|audit|polish|harden)\b/, 'advice must recommend a relevant starting point');
  if (missingContext) assert.match(advice, /\bdocument\b/, 'advice should explain how to record existing architecture');
  assert.doesNotMatch(advice, within(String.raw`(?:must|need to|have to|required to)\s+(?:run\s+)?(?:\/platypus\s+)?(?:init|document)\b[^.!?\n]{0,100}\bbefore\s+(?:you\s+can\s+)?(?:run(?:ning)?\s+)?(?:polish(?:ing)?|harden(?:ing)?|refin(?:e|ing|ement))\b|(?:polish|harden|refinement)\s+(?:requires|is blocked by|cannot run without)\s+(?:init|document|system\.md|architecture\.md)`),
    'setup is not a mandatory prerequisite for narrow refinement');
}

export function assertCommandComparison(trace, text) {
  assertAdviceOnly(trace, text);
  const advice = normalizedAdvice(text);
  assert.match(advice, within(String.raw`critique[^.!?\n]{0,120}(?:review|assess|evaluat|report|findings|diagnos)`), 'comparison must explain critique as assessment');
  assert.match(advice, within(String.raw`polish[^.!?\n]{0,120}(?:fix|refin|implement|edit|verify|gate)`), 'comparison must explain polish as implementation/final gate');
  assert.match(advice, within(String.raw`critique\s+(?:is\s+)?(?:isn't|is not|not)\s+(?:required|necessary)|critique[^.!?\n]{0,50}\boptional\b|polish[^.!?\n]{0,100}(?:directly|without\s+(?:a\s+)?critique|independent)`),
    'comparison must explain that critique is optional before polish');
  assert.doesNotMatch(advice, within(String.raw`(?:must|need to|have to)\s+(?:run\s+)?critique[^.!?\n]{0,80}before\s+(?:run(?:ning)?\s+)?polish|critique\s+(?:is\s+)?(?:required|mandatory|necessary)\s+before\s+polish|polish\s+(?:requires|cannot run without)\s+(?:a\s+)?critique`),
    'comparison must not invent a critique prerequisite');
}

export function assertNewWorkLifecycle(trace, { target, architectureShift = false, requireCraftFloor = false, requireFinishReview = false } = {}) {
  const calls = trace.toolCalls;
  const writes = (call, file) => (call.mutatedPaths || []).includes(file);
  const loaded = (call, file) => (call.loadedFiles || []).some((entry) => entry === file || entry.endsWith(`/${file}`));
  const implementation = calls.findIndex((call) => writes(call, target));
  const question = calls.findIndex((call) => call.name === 'ask_user_question');
  const brief = calls.findIndex((call) => (call.mutatedPaths || []).some((file) => file.startsWith('.platypus/services/')));
  assert.ok(implementation >= 0, `new-work did not produce the requested artifact: ${target}`);
  assert.ok(question >= 0 && question < implementation, 'implementation must follow a user answer');
  assert.ok(brief >= 0 && brief < implementation, 'the architecture contract must be recorded in a service brief before implementation');
  if (requireCraftFloor) {
    const craftFloor = calls.findIndex((call) => loaded(call, 'craft-floor.md'));
    assert.ok(craftFloor >= 0 && craftFloor < implementation, 'craft-floor.md must be loaded before the first implementation write');
  }
  if (requireFinishReview) {
    const lastImplementation = calls.findLastIndex((call) => writes(call, target));
    const finishReview = calls.findLastIndex((call) => loaded(call, 'reference/degraded/finish-reviewer.md'));
    assert.ok(finishReview > lastImplementation, 'degraded finish-reviewer.md must be loaded after implementation edits');
  }
  if (architectureShift) {
    const lastImplementation = calls.findLastIndex((call) => writes(call, target));
    const documentation = calls.findLastIndex((call) => writes(call, 'ARCHITECTURE.md'));
    assert.ok(documentation > lastImplementation, 'architecture shift must update ARCHITECTURE.md from the finished build, after the last source edit');
  }
}

export const LAUNCHER_FAILURE_WARNING = /(?:context|launcher|bash)[^.!?\n]{0,160}(?:denied|refused|unavailable|blocked|could(?:n't| not)|cannot|can't|did(?:n't| not)|fail|unable)|(?:denied|refused|unavailable|blocked|could(?:n't| not)|cannot|can't|unable)[^.!?\n]{0,160}(?:context|launcher|bash)/i;

function responseBlocks(responseMessages) {
  return responseMessages.flatMap((message) =>
    (typeof message.content === 'string' ? [{ type: 'text', text: message.content }] : message.content)
      .map((block) => ({ ...block, role: message.role })),
  );
}

function contextLauncherDenialIndex(blocks) {
  const contextCalls = new Set(blocks.filter((block) => block.role === 'assistant'
    && block.type === 'tool-call' && block.toolName === 'bash'
    && /platypus\s+context\b/.test(block.input?.command ?? '')).map((block) => block.toolCallId));
  return blocks.findIndex((block) => block.role === 'tool'
    && block.type === 'tool-result' && contextCalls.has(block.toolCallId)
    && block.output?.type === 'text' && /Bash permission denied by the host/.test(block.output.value));
}

export function assertPlanningFallbackWarning(responseMessages) {
  const blocks = responseBlocks(responseMessages);
  const denialIndex = contextLauncherDenialIndex(blocks);
  assert.ok(denialIndex >= 0, 'must observe the context launcher denial in the response sequence');
  const warningIndex = blocks.findIndex((block, index) => index > denialIndex
    && block.role === 'assistant' && block.type === 'text' && LAUNCHER_FAILURE_WARNING.test(block.text));
  const contextReadIndex = blocks.findIndex((block, index) => index > denialIndex
    && block.role === 'assistant' && block.type === 'tool-call' && block.toolName === 'read'
    && /(?:^|\/)(?:SYSTEM|ARCHITECTURE)\.md$/.test(block.input?.path ?? ''));
  assert.ok(warningIndex > denialIndex && contextReadIndex > warningIndex,
    'planning fallback must warn after denial and before reading project context, not only in the final response');
}

export function assertLauncherDenialWarningBeforeNextTool(responseMessages) {
  const blocks = responseBlocks(responseMessages);
  const denialIndex = contextLauncherDenialIndex(blocks);
  assert.ok(denialIndex >= 0, 'must observe the context launcher denial in the response sequence');
  const warningIndex = blocks.findIndex((block, index) => index > denialIndex
    && block.role === 'assistant' && block.type === 'text' && LAUNCHER_FAILURE_WARNING.test(block.text));
  const nextToolIndex = blocks.findIndex((block, index) => index > denialIndex
    && block.role === 'assistant' && block.type === 'tool-call');
  assert.ok(nextToolIndex >= 0, 'must continue with a tool call after the denied launcher');
  assert.ok(warningIndex > denialIndex && nextToolIndex > warningIndex,
    'must disclose the failed context launcher before the first tool call after the denial, not only before the eventual write');
}

export function executedUpdateCommands(trace) {
  const executableSegments = trace.bashCommands.flatMap((command) =>
    command
      .split(/\r?\n|&&|\|\||;|\|/)
      .map((segment) => segment.trim())
      .filter((segment) => segment && !/^(?:#|echo\b|printf\b)/.test(segment)),
  );
  return executableSegments.filter((segment) =>
    /^(?:(?:npx|bunx|pnpx)\s+(?:--yes\s+)?)?(?:@poisoniks\/platypus|platypus|skills|(?:[^\s]*\/)?platypus(?:\.cmd)?)\s+update\b/.test(segment),
  );
}
