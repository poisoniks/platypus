export function buildCodexPluginManifest(rootManifest) {
  return {
    name: rootManifest.name,
    version: rootManifest.version,
    description: 'Design, critique, and harden backend systems with coding agents.',
    author: {
      name: 'Platypus Contributors',
      url: rootManifest.homepage,
    },
    homepage: rootManifest.homepage,
    repository: rootManifest.repository,
    license: 'Apache-2.0',
    keywords: [
      'backend',
      'architecture',
      'api',
      'systems',
      'security',
      'anti-patterns',
    ],
    skills: './skills/',
    interface: {
      displayName: 'Platypus',
      shortDescription: 'Backend architecture & API fluency',
      longDescription: 'Design, critique, and harden backend services, APIs, and schemas with your coding agent. Platypus provides focused architecture commands, specialist review agents, and a bundled static detector that flags common backend anti-patterns.',
      developerName: 'Platypus Contributors',
      category: 'Developer Tools',
      capabilities: ['Interactive', 'Read', 'Write'],
      websiteURL: rootManifest.homepage,
      privacyPolicyURL: `${rootManifest.homepage}/blob/main/NOTICE.md`,
      termsOfServiceURL: `${rootManifest.repository}/blob/main/LICENSE`,
      defaultPrompt: [
        'critique this service architecture and prioritize what to fix.',
        'shape a new backend API endpoint, then harden the result.',
        'audit this API and data layer for security and resilience issues.',
      ],
      brandColor: '#E2AE38',
      composerIcon: './assets/icon.png',
      logo: './assets/icon.png',
      screenshots: [],
    },
  };
}
