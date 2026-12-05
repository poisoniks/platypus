import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('..', import.meta.url));

const newWorkFlow = () => ['new-work.md']
  .map((f) => readFileSync(join(ROOT, 'skill/reference', f), 'utf-8').replace(/\r\n?/g, '\n'))
  .join('\n');

describe('skill reference authoring contracts', () => {
  it('never puts page text inside a shell command when saving a report (#1715)', () => {
    for (const file of ['audit.md', 'critique.md']) {
      const text = readFileSync(join(ROOT, 'skill/reference', file), 'utf-8');
      assert.doesNotMatch(text, /IMPECCABLE_(CRITIQUE|REPORT)_META=/, file);
      assert.match(text, /--meta /, file);
    }
  });

  it('keeps direction contracts in development-only surface briefs', () => {
    const newWork = readFileSync(join(ROOT, 'skill/reference/new-work.md'), 'utf-8').replace(/\r\n?/g, '\n');
    const recordDecision = newWork.match(/## 5\. Record the decision\n([\s\S]*?)\n## 6\./)?.[1] ?? '';

    assert.match(recordDecision, /development-only contract/);
    assert.match(recordDecision, /under `## Direction contract` in the relevant surface brief/);
    assert.match(recordDecision, /read the brief once more/i);
    assert.match(recordDecision, /all six contract blocks and the seed reference/);
    assert.match(recordDecision, /SEED REFERENCE concept-seed printed .*never the raw seed key/);

    for (const block of ['THESIS', 'OWN-WORLD', 'STORY', 'FIRST VIEWPORT', 'FORM', 'FINISH']) {
      assert.match(recordDecision, new RegExp(`${block}:`));
    }

    for (const browserArtifact of [
      /HTML or framework comments/,
      /hidden DOM/,
      /<template>/,
      /`data-\*` attributes/,
      /serialized props or state/,
      /React Server Component payloads/,
      /client bundles/,
      /metadata or JSON-LD/,
      /accessibility-only text/,
    ]) {
      assert.match(recordDecision, browserArtifact);
    }

    assert.match(recordDecision, /Never copy the direction contract into implementation source or any browser-delivered artifact/);
    assert.doesNotMatch(newWork, /contract in the artifact's opening comment/);
    assert.doesNotMatch(newWork, /survives the production build/);
    assert.doesNotMatch(newWork, /grep the built output/);
    assert.doesNotMatch(newWork, /emitted markup/);
    assert.doesNotMatch(newWork, /first child of the document's body/);
  });

  it('collects the existing-DESIGN.md choice before the documenter writes', () => {
    const newWork = readFileSync(join(ROOT, 'skill/reference/new-work.md'), 'utf-8').replace(/\r\n?/g, '\n');
    const documenter = readFileSync(join(ROOT, 'skill/agents/impeccable-documenter.md'), 'utf-8').replace(/\r\n?/g, '\n');
    const handoff = newWork.match(/After the last correction[\s\S]*?<!-- rule:skill-documenter-records-the-world -->/)?.[0] ?? '';
    const inputContract = documenter.match(/## Input Contract\n([\s\S]*?)\n## Workflow/)?.[1] ?? '';

    assert.match(handoff, /\{\{ask_instruction\}\} Offer refresh, overwrite, or merge/);
    assert.ok(handoff.indexOf('{{ask_instruction}}') < handoff.indexOf('spawn the shipped documenter'), 'the choice is collected before the documenter is spawned');
    assert.match(inputContract, /refresh, overwrite, or merge/);
    assert.doesNotMatch(documenter, /update, not replace/);
    assert.match(documenter, /no choice arrived, write nothing/);
  });

  it('skips the detector and its degraded banner on native critique targets', () => {
    const critique = readFileSync(join(ROOT, 'skill/reference/critique.md'), 'utf-8').replace(/\r\n?/g, '\n');
    const orchestration = critique.match(/### Assessment Orchestration\n([\s\S]*?)\n<codex>/)?.[1] ?? '';

    assert.match(orchestration, /\*\*Native platforms\*\* \(`ios` \/ `android` \/ `adaptive`\): Assessment B does not apply/);
    assert.match(orchestration, /skip both sub-agent gates below, the Codex permission question included/);
    assert.match(critique, /Native platforms run A alone \(see Assessment Orchestration\)/);
    assert.match(critique, /- Native: `Method: design review only \(detector not applicable, native platform\)`/);
    assert.match(critique, /write `not applicable \(native platform\)` instead/);
  });

  it('keeps critique a fresh review that reads the earlier snapshot last', () => {
    const critique = readFileSync(join(ROOT, 'skill/reference/critique.md'), 'utf-8').replace(/\r\n?/g, '\n');
    const assessmentA = critique.match(/### Assessment A: Design Review\n([\s\S]*?)\n### Assessment B/)?.[1] ?? '';
    const sinceLastRun = critique.match(/### Deliver the Report\n[\s\S]*?\n### Since Last Run\n([\s\S]*?)\n### Persist the Snapshot/)?.[1] ?? '';

    assert.match(assessmentA, /every defect as its own finding/);
    assert.doesNotMatch(assessmentA, /snapshot|\.impeccable\/critique/);
    assert.match(critique, /#### All Findings\n/);
    assert.match(sinceLastRun, /`closed: true`/, 'the earlier snapshot is opened after the report is delivered and before this run is saved');
  });

  it('uses an exact content fingerprint before inheriting a critique snapshot', () => {
    const critique = readFileSync(join(ROOT, 'skill/reference/critique.md'), 'utf-8').replace(/\r\n?/g, '\n');
    const polish = readFileSync(join(ROOT, 'skill/reference/polish.md'), 'utf-8').replace(/\r\n?/g, '\n');

    assert.match(critique, /records an exact content fingerprint/);
    assert.match(polish, /compares the file's exact current content fingerprint/);
    assert.match(polish, /Unchanged staged, unstaged, or untracked content remains current/);
    assert.match(polish, /any byte change, deletion, or replacement with a non-file closes the backlog/);
    assert.match(polish, /latest "<resolved target>" --json/);
    assert.match(polish, /exact `snapshot_file` identity/);
    assert.match(polish, /close "<resolved target>" "<snapshot_file returned by latest>"/);
    assert.match(polish, /if a newer critique landed meanwhile, its backlog stays live/);
    assert.doesNotMatch(polish, /git status|git log/);
  });

  it('keeps touch-gesture verification in the audit and harden references', () => {
    const audit = readFileSync(join(ROOT, 'skill/reference/audit.md'), 'utf-8').replace(/\r\n?/g, '\n');
    const harden = readFileSync(join(ROOT, 'skill/reference/harden.md'), 'utf-8').replace(/\r\n?/g, '\n');
    const responsive = audit.match(/### 4\. Responsive Design\n([\s\S]*?)\n### 5\./)?.[1] ?? '';
    const edgeCases = harden.match(/### Edge Cases & Boundary Conditions\n([\s\S]*?)\n### /)?.[1] ?? '';
    const verifyHardening = harden.match(/## Verify Hardening\n([\s\S]*?)(?:\n## |$)/)?.[1] ?? '';

    assert.match(responsive, /\*\*Broken touch interaction\*\*/);
    assert.match(responsive, /what stayed untested/);
    assert.match(responsive, /Exercise the gesture when a browser tool can synthesize touch/);
    assert.match(edgeCases, /\*\*Interrupted gestures\*\*[\s\S]*works without a reload/);
    assert.match(edgeCases, /clear the dragging state and release capture/);
    assert.match(verifyHardening, /\*\*Interrupted gestures\*\*/);
  });

  it('reads project personas from PRODUCT.md, not the retired Design Context section (#985)', () => {
    const critique = readFileSync(join(ROOT, 'skill/reference/critique.md'), 'utf-8');
    assert.doesNotMatch(critique, /Design Context/);
    assert.match(critique, /PRODUCT\.md has a `## Users` section/);
  });

  it('keeps audit score-table dimensions aligned with their numbered sections', () => {
    for (const filename of ['audit.md']) {
      const audit = readFileSync(join(ROOT, `skill/reference/${filename}`), 'utf-8').replace(/\r\n?/g, '\n');
      const sections = [...audit.matchAll(/^### ([1-5])\. (.+?)(?: \([^\n]+\))?$/gm)].map((match) => [
        match[1],
        match[2],
      ]);
      const scores = [...audit.matchAll(/^\| ([1-5]) \| ([^|]+?) \|/gm)].map((match) => [
        match[1],
        match[2].trim(),
      ]);

      assert.deepEqual(scores, sections, filename);
    }
  });
});
