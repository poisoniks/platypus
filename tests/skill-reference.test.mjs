import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('..', import.meta.url));

describe('skill reference authoring contracts', () => {
  it('never puts report text inside a shell command when saving a report (#1715)', () => {
    for (const file of ['audit.md', 'critique.md']) {
      const text = readFileSync(join(ROOT, 'skill/reference', file), 'utf-8');
      assert.doesNotMatch(text, /PLATYPUS_(CRITIQUE|REPORT|AUDIT)_META=/, file);
      assert.match(text, /--meta /, file);
    }
  });

  it('keeps architecture contracts in development-only service briefs', () => {
    const newWork = readFileSync(join(ROOT, 'skill/reference/new-work.md'), 'utf-8').replace(/\r\n?/g, '\n');
    const recordDecision = newWork.match(/## 3\. Record the Architecture Contract\n([\s\S]*?)\n## 4\./)?.[1] ?? '';

    assert.match(recordDecision, /development-only \*\*Architecture Contract\*\*/);
    assert.match(recordDecision, /under `## Architecture contract` in the target's service brief/);
    assert.match(recordDecision, /platypus service-brief write/);
    assert.match(recordDecision, /read the persisted brief once more/i);

    for (const block of ['MODE', 'BOUNDARY', 'CONTRACT', 'DATA & TRANSACTIONS', 'FAILURE MODES', 'FINISH']) {
      assert.match(recordDecision, new RegExp(`\\*\\*${block}:\\*\\*`));
    }

    for (const leakedSurface of [
      /API responses/,
      /OpenAPI\/GraphQL\/Protobuf descriptions/,
      /SQL comments/,
      /HTTP headers/,
      /client bundles/,
      /error payloads/,
    ]) {
      assert.match(recordDecision, leakedSurface);
    }

    assert.match(recordDecision, /Never leak the development-only Architecture Contract into runtime or shipping artifacts/);
  });

  it('collects the existing-ARCHITECTURE.md choice before the documenter writes', () => {
    const newWork = readFileSync(join(ROOT, 'skill/reference/new-work.md'), 'utf-8').replace(/\r\n?/g, '\n');
    const documenter = readFileSync(join(ROOT, 'skill/agents/platypus-documenter.md'), 'utf-8').replace(/\r\n?/g, '\n');
    const handoff = newWork.match(/## 6\. Architecture Doc Handoff[\s\S]*$/)?.[0] ?? '';
    const inputContract = documenter.match(/## Input Contract\n([\s\S]*?)\n## Workflow/)?.[1] ?? '';

    assert.match(handoff, /\{\{ask_instruction\}\} Offer refresh, overwrite, or merge/);
    assert.ok(handoff.indexOf('{{ask_instruction}}') < handoff.indexOf('Spawn `platypus-documenter`'), 'the choice is collected before the documenter is spawned');
    assert.match(inputContract, /`refresh`, `overwrite`, or `merge`/);
    assert.match(documenter, /if it exists and no choice arrived, write nothing/);
  });

  it('keeps critique a fresh review that reads the earlier snapshot last', () => {
    const critique = readFileSync(join(ROOT, 'skill/reference/critique.md'), 'utf-8').replace(/\r\n?/g, '\n');
    const assessmentA = critique.match(/### Assessment A: Backend Architecture & DX Review \(Isolated\)\n([\s\S]*?)\n### Assessment B/)?.[1] ?? '';
    const deliver = critique.match(/### Deliver, Check History, Persist & Close\n([\s\S]*)$/)?.[1] ?? '';

    assert.match(assessmentA, /every defect as its own finding/);
    assert.doesNotMatch(assessmentA, /snapshot|\.platypus\/critique/);
    assert.match(critique, /\*\*All Findings:\*\*/);
    assert.match(deliver, /Since Last Run[\s\S]*closed: true/);
  });

  it('uses an exact content fingerprint before inheriting a critique snapshot', () => {
    const polish = readFileSync(join(ROOT, 'skill/reference/polish.md'), 'utf-8').replace(/\r\n?/g, '\n');

    assert.match(polish, /exact current content fingerprint/);
    assert.match(polish, /latest "<resolved target>" --json/);
    assert.match(polish, /exact `snapshot_file` identity/);
    assert.match(polish, /close "<resolved target>" "<snapshot_file returned by latest>"/);
    assert.match(polish, /if a newer critique landed meanwhile/);
    assert.doesNotMatch(polish, /git status|git log/);
  });

  it('keeps audit score-table dimensions aligned with numbered sections and specialist delegation', () => {
    const audit = readFileSync(join(ROOT, 'skill/reference/audit.md'), 'utf-8').replace(/\r\n?/g, '\n');
    const sections = [...audit.matchAll(/^### ([1-5])\. (.+)$/gm)].map((match) => [
      match[1],
      match[2].trim(),
    ]);
    const scores = [...audit.matchAll(/^\| ([1-5]) \| ([^|]+?) \|/gm)].map((match) => [
      match[1],
      match[2].trim(),
    ]);

    assert.deepEqual(scores, sections);
    assert.match(audit, /platypus-security-reviewer/);
    assert.match(audit, /platypus-data-reviewer/);
    assert.match(audit, /reference\/degraded\/security-reviewer\.md/);
    assert.match(audit, /reference\/degraded\/data-reviewer\.md/);
  });

  it('contains zero residual frontend Impeccable artifacts or terms under skill/', () => {
    const files = [
      join(ROOT, 'skill/SKILL.src.md'),
      ...readdirSync(join(ROOT, 'skill/reference')).map((f) => join(ROOT, 'skill/reference', f)),
      ...readdirSync(join(ROOT, 'skill/agents')).map((f) => join(ROOT, 'skill/agents', f)),
    ];
    const forbidden = /\b(surface-brief|design-compact|design-lookup|concept-seed|live-server|font-fetch|comp-diff)\b/;
    const legacyDocs = /\b(PRODUCT\.md|DESIGN\.md)\b/;
    for (const file of files) {
      const content = readFileSync(file, 'utf-8');
      assert.doesNotMatch(content, forbidden, file);
      if (file.endsWith('init.md')) {
        const stripped = content.replace(/Do not modify `PRODUCT\.md` or `DESIGN\.md`[^\n]*/, '');
        assert.doesNotMatch(stripped, legacyDocs, file);
      } else {
        assert.doesNotMatch(content, legacyDocs, file);
      }
    }
  });
});
