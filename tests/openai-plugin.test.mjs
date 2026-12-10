import { afterEach, beforeEach, describe, it } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { stageOpenAIPlugin } from '../scripts/lib/openai-plugin.js';

function write(root, rel, contents) {
  const abs = path.join(root, rel);
  fs.mkdirSync(path.dirname(abs), { recursive: true });
  fs.writeFileSync(abs, contents);
}

describe('OpenAI plugin staging', () => {
  let root;
  let dist;

  beforeEach(() => {
    root = fs.mkdtempSync(path.join(os.tmpdir(), 'platypus-openai-plugin-'));
    dist = path.join(root, 'dist');

    write(root, '.claude-plugin/plugin.json', JSON.stringify({
      name: 'platypus',
      version: '3.9.1',
      author: {
        name: 'Paul Bakaus',
        email: 'paul@example.com',
      },
      homepage: 'https://example.com',
      repository: 'https://github.com/poisoniks/platypus',
    }));
    write(root, 'scripts/lib/assets/plugin-icon.png', 'icon');

    write(
      root,
      'dist/codex/.codex/skills/platypus/SKILL.md',
      '---\nname: platypus\n---\n\nUse $platypus. Run .codex/skills/platypus/scripts/context.mjs.\n',
    );
    write(
      root,
      'dist/codex/.codex/skills/platypus/agents/openai.yaml',
      'interface:\n  display_name: Platypus\n',
    );
    write(
      root,
      'dist/codex/.codex/skills/platypus/agents/platypus_asset_producer.toml',
      'name = "platypus_asset_producer"\n',
    );

    // A Claude payload exists too. The OpenAI stage must never read it.
    write(
      root,
      'dist/claude-code/.claude/skills/platypus/SKILL.md',
      '---\nname: platypus\n---\n\nUse /platypus. Run .claude/skills/platypus/scripts/context.mjs.\n',
    );
  });

  afterEach(() => {
    fs.rmSync(root, { recursive: true, force: true });
  });

  it('packages the Codex skill, agents, manifest, and icon, with no bundled hook', () => {
    const pluginRoot = stageOpenAIPlugin(root, dist);
    const skill = fs.readFileSync(path.join(pluginRoot, 'skills/platypus/SKILL.md'), 'utf8');
    const manifest = JSON.parse(fs.readFileSync(path.join(pluginRoot, '.codex-plugin/plugin.json'), 'utf8'));

    assert.match(skill, /\$platypus/);
    assert.match(skill, /\.codex\/skills\/platypus/);
    assert.doesNotMatch(skill, /(?:^|[\s`(])\/platypus\b/m);
    assert.doesNotMatch(skill, /\.claude\/skills\/platypus/);

    assert.ok(fs.existsSync(path.join(pluginRoot, 'skills/platypus/agents/openai.yaml')));
    assert.ok(fs.existsSync(path.join(
      pluginRoot,
      'skills/platypus/agents/platypus_asset_producer.toml',
    )));
    assert.ok(fs.existsSync(path.join(pluginRoot, 'assets/icon.png')));

    assert.equal(manifest.skills, './skills/');
    assert.deepEqual(manifest.author, {
      name: 'Platypus Contributors',
      url: 'https://example.com',
    });
    assert.equal('email' in manifest.author, false);
    assert.equal(manifest.interface.shortDescription, 'Backend architecture & API fluency');
    assert.equal(manifest.interface.category, 'Developer Tools');
    // OpenAI's review no longer accepts plugins that bundle hooks.
    assert.equal(fs.existsSync(path.join(pluginRoot, 'hooks')), false);
    assert.equal('hooks' in manifest, false);
    assert.doesNotMatch(manifest.interface.longDescription, /as you work/);
  });
});

describe('OpenAI plugin release step', () => {
  it('reminds a skill release to upload the ChatGPT package (#1023)', () => {
    const release = fs.readFileSync(new URL('../scripts/release.mjs', import.meta.url), 'utf8');
    const skill = release.match(/\n  skill: \{([\s\S]*?)\n  \},/)?.[1] ?? '';
    const hint = skill.match(/postReleaseHint:\s*\n?\s*(['`])([\s\S]*?)\1,/)?.[2] ?? '';
    assert.match(hint, /dist\/openai-plugin\.zip/);
    assert.match(hint, /docs\/openai-plugin-submission\.md/);
  });
});
