# Third-Party Notices

This project includes content derived from third-party work, used under the terms of its original license.

## Impeccable (Upstream Derivative Work Notice — Apache-2.0 Section 4b)

Platypus (`https://github.com/poisoniks/platypus`) is a modified derivative work forked from **Impeccable** (`https://github.com/pbakaus/impeccable`), stripped of frontend UI/UX, browser extension, account/Pro, and remote MCP subsystems and repurposed for backend architecture, API, data, and systems engineering.

**Original work:** https://github.com/pbakaus/impeccable
**Original license:** Apache License 2.0 (see root `LICENSE`)
**Copyright:** 2025 Paul Bakaus

## wshobson/agents

Platypus's backend skill playbooks and specialist subagent guidance (`skill/`) adapt backend architecture, API design, database design/migration, security, observability, and incident-response material from `wshobson/agents` (`plugins/`).

**Original work:** https://github.com/wshobson/agents
**Original license:** MIT
**Copyright:** Copyright (c) 2024 Seth Hobson
**Adapted plugins:** `backend-development`, `backend-api-security`, `database-design`, `database-migrations`, `database-cloud-optimization`, `c4-architecture`, `observability-monitoring`, `distributed-debugging`, `incident-response`, `data-validation-suite`, `security-scanning`, `comprehensive-review`, `performance-testing-review`, `application-performance`, `api-scaffolding`, `api-testing-observability`, `documentation-generation`, `deployment-strategies`.

```text
MIT License

Copyright (c) 2024 Seth Hobson

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

---

*Temporary upstream notices below remain in place until Phase 2 removes `skill/reference/{ios,android}.md` and `extension/` from the repository.*

## Platform Design Skills

The `skill/reference/ios.md` and `skill/reference/android.md` platform reference files are distilled from ehmo's `platform-design-skills` (Apple Human Interface Guidelines and Material Design 3 rules), rewritten in Impeccable's voice.

**Original work:** https://github.com/ehmo/platform-design-skills
**Original license:** MIT
**Author:** ehmo

## Fonts in the browser extension

The browser extension ships two fonts under `extension/fonts/`, each with its licence text beside it.

**Albert Sans** (`albertsans.ttf`)
**Original work:** https://github.com/usted/Albert-Sans
**Original license:** SIL Open Font License 1.1 (`albertsans-OFL.txt`)
**Copyright:** 2021 The Albert Sans Project Authors

**Alumni Sans** (`alumnisans.ttf`)
**Original work:** https://github.com/googlefonts/alumni
**Original license:** SIL Open Font License 1.1 (`alumnisans-OFL.txt`)
**Copyright:** 2015 The Alumni Sans Project Authors

## Consent rules in the browser extension

The browser extension's journeys answer cookie and consent banners with DuckDuckGo's autoconsent: its engine and rule set, unmodified, ship in `extension/walks/consent-rules.js` behind a small bridge of our own.

**Original work:** https://github.com/duckduckgo/autoconsent (its `dist/autoconsent.playwright.js` and `rules/compact-rules.json`, at the version named on the first line of `consent-rules.js`)
**Original license:** Mozilla Public License 2.0, https://mozilla.org/MPL/2.0/ (the whole of `consent-rules.js`, our bridge included; the rest of this repository is Apache-2.0)
**Copyright:** DuckDuckGo, Inc.
