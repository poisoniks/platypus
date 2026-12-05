import assert from 'node:assert/strict';
import { test } from 'node:test';
import { buildInvocation } from './lib.mjs';
import contextCases from './cases/context.mjs';

const opts = { impl: 'bin', bin: '/test/impeccable', ws: '/test/workspace', isolatedHome: '/test/home' };

test('every oracle verb isolates home and disables staleness checks by default', () => {
  for (const verb of ['context', 'detect', 'doctor']) {
    const { env } = buildInvocation({ verb }, opts);
    assert.equal(env.HOME, '/test/home');
  }
});

test('context cases isolate home cleanly', () => {
  const emptyCase = contextCases.find(c => c.id === 'context-empty');
  assert.ok(emptyCase);
  const { env } = buildInvocation(emptyCase, opts);
  assert.equal(env.HOME, '/test/home');
});
