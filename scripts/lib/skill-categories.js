/**
 * Category map for user-invocable skills, consumed by the provider
 * transformers.
 */

export const SKILL_CATEGORIES = {
  // PLAN & SET UP
  platypus: 'setup',
  init: 'setup',
  document: 'setup',
  shape: 'setup',
  extract: 'setup',
  // EVALUATE
  critique: 'evaluate',
  audit: 'evaluate',
  // BUILD & DOMAIN
  contract: 'domain',
  schema: 'domain',
  orchestrate: 'domain',
  observe: 'domain',
  // REFINE & SHIP
  harden: 'ship',
  optimize: 'ship',
  distill: 'ship',
  clarify: 'ship',
  polish: 'ship',
};

export const CATEGORY_ORDER = ['setup', 'evaluate', 'domain', 'ship'];
