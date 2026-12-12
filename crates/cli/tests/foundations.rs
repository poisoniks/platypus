//! `platypus foundations --json` on small projects built in temp dirs:
//! each check's pass and fail, and what an empty folder reports.
use serde_json::Value;
use std::path::Path;
use std::process::{Command, Stdio};

fn foundations(dir: &Path) -> Value {
    // Nothing answers here: the registry's items stay unsettled.
    foundations_with(dir, "http://127.0.0.1:9")
}

fn foundations_with(dir: &Path, registry: &str) -> Value {
    let home = dir.parent().unwrap().join(format!(
        "{}-home",
        dir.file_name().unwrap().to_string_lossy()
    ));
    std::fs::create_dir_all(&home).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_platypus"))
        .args(["foundations", "--json"])
        .current_dir(dir)
        .env_clear()
        .envs(
            ["PATH", "SystemRoot", "TEMP", "TMP"]
                .iter()
                .filter_map(|k| std::env::var(k).ok().map(|v| (*k, v))),
        )
        .env("PLATYPUS_HOME", &home)
        .env("HOME", &home)
        .env("CI", "1")
        .env("PLATYPUS_NPM_REGISTRY", registry)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&home);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.email=t@example.com", "-c", "user.name=t"])
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

const WORKFLOW_TESTS: &str = "on:\n  pull_request:\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: npm ci\n      - run: npm test\n";
const WORKFLOW_BUILD: &str =
    "on: [push]\njobs:\n  build:\n    steps:\n      - run: npm run build\n";
const REACT: &str = r#"{"dependencies":{"react":"19.0.0"},"scripts":{"dev":"vite"}}"#;
const EXPRESS: &str = r#"{"dependencies":{"express":"5.0.0"},"scripts":{"dev":"node src/index.js"}}"#;

#[test]
fn each_check_passes_and_fails_on_its_own_evidence() {
    // Catches: a check that misses its pass evidence, passes without it, or
    // claims an item it can't judge (an unknown framework, a non-web project).
    let stripe = format!("sk_{}_{}", "live", "4eC39HqLyjWDarjtT1zdp7dcAbCdEf12");
    let pem_body = "MIIEpAIBAAKCAQEA3Tz2mr7SZiAMfQyuvBjM9Oi4eFkE1JZhqrJr7Lw0xQ9vQb8Z\n".repeat(3);
    let github = format!("ghp_{}", "R8x2Kq9LmZ4vT7wN1pB6sD3fH5jY0cE2gA8u");
    let google = format!("AI{}{}", "za", "R8x2Kq9LmZ4vT7wN1pB6sD3fH5jY0cE2gA8");
    let big: String = (0..1_200)
        .map(|i| format!("export const v{i} = {i};\n"))
        .collect();
    #[rustfmt::skip]
    let cases: Vec<(&str, Vec<(&str, String)>, bool, &str, Option<&str>)> = vec![
        ("review 1 pnpm -r test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: pnpm -r test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 pnpm --filter web test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: pnpm --filter web test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 yarn workspaces foreach -A run test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: yarn workspaces foreach -A run test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 node --test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: node --test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 make test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: make test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 make check", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: make check\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 just test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: just test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 turbo run test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: turbo run test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 nx test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: nx test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 nx run-many -t test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: nx run-many -t test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 deno test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: deno test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 tox", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: tox\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 nox", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: nox\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 mvn test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: mvn test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 mvn verify", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: mvn verify\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 gradle test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: gradle test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 gradle check", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: gradle check\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 dotnet test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: dotnet test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 swift test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: swift test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 mix test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: mix test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 phpunit", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: phpunit\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 rspec", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: rspec\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 bundle exec rake test", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: bundle exec rake test\n".into())], false, "ci-runs-tests", Some("checked")),
        ("review 1 unknown command", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: ./scripts/verify\n".into())], false, "ci-runs-tests", None),
        ("review 1 setup only", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - uses: actions/checkout@v4\n      - uses: actions/setup-node@v4\n".into())], false, "ci-runs-tests", Some("failing")),
        ("review 5 npm", vec![("package.json", "{\"main\":\"index.js\"}".into())], false, "infrastructure-as-code", None),
        ("review 5 crate", vec![("Cargo.toml", "[package]\nname=\"lib\"\n".into())], false, "infrastructure-as-code", None),
        ("review 5 gem", vec![("x.gemspec", "Gem::Specification.new {}".into())], false, "infrastructure-as-code", None),
        ("review 5 pypi", vec![("pyproject.toml", "[project]\nname=\"lib\"\n".into())], false, "infrastructure-as-code", None),
        ("review 9 commented step", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - uses: actions/checkout@v4\n      # - run: npm test\n".into())], false, "ci-runs-tests", Some("failing")),
        ("review 10 bootstrap", vec![("package.json", "{}".into()), ("README.md", "Bootstrapped with `npx create-next-app`.".into())], false, "readme-runs", Some("failing")),
        ("review 10 prose", vec![("README.md", "Please npm install then npm run dev.".into()), ("package.json", "{\"scripts\":{\"dev\":\"vite\"}}".into())], false, "readme-runs", Some("failing")),
        ("review 10 spans", vec![("README.md", "Install with `npm install`, then `npm run dev`.".into()), ("package.json", "{\"scripts\":{\"dev\":\"vite\"}}".into())], false, "readme-runs", Some("checked")),
        ("readme npx runner", vec![("package.json", "{}".into()), ("README.md", "Run `npx vite`.".into())], false, "readme-runs", Some("checked")),
        ("CI echo is not tests", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  test:\n    steps:\n      - run: echo npm test\n".into())], false, "ci-runs-tests", Some("failing")),
        ("CI recognised non-test steps", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  ci:\n    steps:\n      - run: npm ci\n      - run: npm run build\n      - run: npm run lint\n      - run: npm run format\n      - run: npm run typecheck\n      - run: npm run deploy\n      - run: echo done\n".into())], false, "ci-runs-tests", Some("failing")),
        ("CI unknown script among known commands", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  ci:\n    steps:\n      - run: npm ci\n      - run: ./scripts/ci.sh\n      - run: npm run build\n".into())], false, "ci-runs-tests", None),
        ("CI unknown make task", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  ci:\n    steps:\n      - run: make ci\n".into())], false, "ci-runs-tests", None),
        ("CI unknown task runner", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  ci:\n    steps:\n      - run: task all\n".into())], false, "ci-runs-tests", None),
        ("CI unknown binary", vec![(".github/workflows/ci.yml", "on: [push]\njobs:\n  ci:\n    steps:\n      - run: custom-ci\n".into())], false, "ci-runs-tests", None),
        ("A Firebase web config", vec![("src/firebase.ts", format!(r#"const firebaseConfig = {{ apiKey: "{google}", authDomain: "x.firebaseapp.com", messagingSenderId: "123" }};"#))], true, "secrets-out-of-repo", Some("checked")),
        ("A Firebase marker authDomain", vec![("src/firebase.ts", format!("authDomain {google}"))], true, "secrets-out-of-repo", Some("checked")),
        ("A Firebase marker firebaseapp.com", vec![("src/firebase.ts", format!("firebaseapp.com {google}"))], true, "secrets-out-of-repo", Some("checked")),
        ("A Firebase marker messagingSenderId", vec![("src/firebase.ts", format!("messagingSenderId {google}"))], true, "secrets-out-of-repo", Some("checked")),
        ("A Google key without Firebase", vec![("src/maps.ts", format!(r#"const key = "{google}";"#))], true, "secrets-out-of-repo", Some("failing")),
        ("A android/google-services.json", vec![("android/google-services.json", google.clone())], true, "secrets-out-of-repo", Some("checked")),
        ("A ios/GoogleService-Info.plist", vec![("ios/GoogleService-Info.plist", google.clone())], true, "secrets-out-of-repo", Some("checked")),
        ("A Firebase with other secret", vec![("src/firebase.ts", format!("authDomain {google} {stripe}"))], true, "secrets-out-of-repo", Some("failing")),
        ("B keycloak", vec![(".env", "KEYCLOAK_URL=http://localhost:8080\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B keyboard", vec![(".env", "KEYBOARD=us\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B braced reference", vec![(".env", "STRIPE_KEY=${STRIPE_KEY}\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B reference", vec![(".env", "STRIPE_KEY=$STRIPE_KEY\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B your hyphen", vec![(".env", "API_KEY=your-api-key-here\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B changeme", vec![(".env", "SECRET_KEY=changeme\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B public DSN", vec![(".env", "SENTRY_DSN=https://abc@o1.ingest.sentry.io/42\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B secret URL without password", vec![(".env", "API_KEY=https://example.com\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B change-me", vec![(".env", "API_KEY=change-me\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B your underscore", vec![(".env", "API_KEY=your_key\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B xxx", vec![(".env", "API_KEY=xxxx\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B angle", vec![(".env", "API_KEY=<insert-key>\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B example", vec![(".env", "API_KEY=example\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B placeholder", vec![(".env", "API_KEY=placeholder\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B todo", vec![(".env", "API_KEY=todo\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B dummy", vec![(".env", "API_KEY=dummy\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B test", vec![(".env", "API_KEY=test\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("B real value", vec![(".env", "STRIPE_KEY=4eC39HqLyjWDarjtT1zdp7dc\n".into())], true, "secrets-out-of-repo", Some("failing")),
        ("B URL password", vec![(".env", "SENTRY_DSN=https://user:secret@localhost/42\n".into())], true, "secrets-out-of-repo", Some("failing")),
        ("E notes only ci-runs-tests", vec![("README.md", "# Notes\n".into()), ("notes/ideas.txt", "Ideas\n".into())], false, "ci-runs-tests", None),
        ("E notes only infrastructure-as-code", vec![("README.md", "# Notes\n".into()), ("notes/ideas.txt", "Ideas\n".into())], false, "infrastructure-as-code", None),
        ("E notes only readme-runs", vec![("README.md", "# Notes\n".into()), ("notes/ideas.txt", "Ideas\n".into())], false, "readme-runs", None),
        ("ci pass", vec![("package.json", REACT.into()), (".github/workflows/ci.yml", WORKFLOW_TESTS.into())], false, "ci-runs-tests", Some("checked")),
        ("ci no tests", vec![("package.json", REACT.into()), (".github/workflows/ci.yml", WORKFLOW_BUILD.into())], false, "ci-runs-tests", Some("failing")),
        ("dependabot", vec![("package.json", REACT.into()), (".github/dependabot.yml", "version: 2\n".into())], false, "dependency-scanning", Some("checked")),
        ("no dependabot", vec![("package.json", REACT.into())], false, "dependency-scanning", Some("failing")),
        ("no manifest", vec![("README.md", "# Notes\n".into())], false, "dependency-scanning", None),
        ("key past the read cap", vec![("src/data.ts", format!("{}export const key = \"{stripe}\";\n", "// padding\n".repeat(60_000)))], true, "secrets-out-of-repo", Some("failing")),
        ("readme script only in a nested app", vec![("package.json", "{}".into()), ("apps/web/package.json", REACT.into()), ("README.md", "```\nnpm install\nnpm run dev\n```\n".into())], false, "readme-runs", Some("failing")),
        ("a PEM header alone", vec![("src/auth.ts", "// expects -----BEGIN RSA PRIVATE KEY-----\nconst ok = pem.includes('-----BEGIN RSA PRIVATE KEY-----');\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("a PEM key with its body", vec![("deploy/key.pem", format!("-----BEGIN RSA PRIVATE KEY-----\n{}\n-----END RSA PRIVATE KEY-----\n", pem_body))], true, "secrets-out-of-repo", Some("failing")),
        ("placeholder keys in a redaction test", vec![("test/redact.spec.ts", "redact(\"AKIAABCDEFGHIJKLMNOP\");\nredact(\"ghp_abcdefghijklmnopqrstuvwxyz0123456789\");\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("a realistic key in a test file", vec![("test/redact.spec.ts", format!("redact(\"{github}\");\n"))], true, "secrets-out-of-repo", Some("failing")),
        ("public names in a tracked env file", vec![(".env.production", "PUBLIC_POSTHOG_PROJECT_TOKEN=phc_123\nPUBLIC_POSTHOG_HOST=https://eu.posthog.com\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("a password in a tracked env file", vec![(".env.production", "APP_NAME=shop\nDATABASE_PASSWORD=hunter2\n".into())], true, "secrets-out-of-repo", Some("failing")),
        ("a tracked env example", vec![(".env.example", "STRIPE_SECRET_KEY=\nDATABASE_URL=postgres://user:password@localhost/db\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("app.json is no infrastructure", vec![("package.json", r#"{"dependencies":{"expo":"52.0.0","react-native":"0.76.0"}}"#.into()), ("app.json", "{\"expo\":{}}\n".into())], false, "infrastructure-as-code", Some("failing")),
        ("a public env file", vec![(".env.production", "NEXT_PUBLIC_SITE_URL=https://example.com\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("the AWS documentation key", vec![("README.md", "Set `AWS_ACCESS_KEY_ID=AKIAIOSFODNN7EXAMPLE`.\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("an openssh private key", vec![("deploy/id_ed25519", format!("-----BEGIN OPENSSH PRIVATE {}-----\nb3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZW\n{}-----END OPENSSH PRIVATE KEY-----\n", "KEY", pem_body))], true, "secrets-out-of-repo", Some("failing")),
        ("tracked key", vec![("src/config.ts", format!("export const key = \"{stripe}\";\n"))], true, "secrets-out-of-repo", Some("failing")),
        ("tracked env", vec![(".env", "TOKEN=1\n".into()), (".env.example", "TOKEN=\n".into())], true, "secrets-out-of-repo", Some("failing")),
        ("clean repo", vec![(".env.example", "TOKEN=\n".into()), ("src/a.ts", "export {};\n".into())], true, "secrets-out-of-repo", Some("checked")),
        ("sentry server sdk", vec![("package.json", r#"{"dependencies":{"express":"5.0.0","@sentry/node":"9.0.0"}}"#.into()), ("src/index.ts", "export {};\n".into())], false, "error-tracking", Some("checked")),
        ("sentry python sdk", vec![("requirements.txt", "fastapi\nsentry-sdk\n".into()), ("app/main.py", "from fastapi import FastAPI\n".into())], false, "error-tracking", Some("checked")),
        ("no server error tracking", vec![("package.json", EXPRESS.into()), ("src/index.ts", "export {};\n".into())], false, "error-tracking", Some("failing")),
        ("posthog exception capture in a snippet", vec![("package.json", EXPRESS.into()), ("src/analytics.ts", "posthog.init('k', { capture_exceptions: true });\n".into())], false, "error-tracking", Some("checked")),
        ("exception capture switched off", vec![("package.json", EXPRESS.into()), ("src/analytics.ts", "posthog.init('k', { capture_exceptions: false });\n".into())], false, "error-tracking", Some("failing")),
        ("exception capture in a comment", vec![("package.json", EXPRESS.into()), ("src/analytics.ts", "/* capture_exceptions later */\nexport {};\n".into())], false, "error-tracking", Some("failing")),
        ("healthz route in express", vec![("package.json", EXPRESS.into()), ("src/index.ts", "app.get('/healthz', (_req, res) => res.send('ok'));\n".into())], false, "health-endpoints", Some("checked")),
        ("health route in fastapi", vec![("requirements.txt", "fastapi\n".into()), ("app/main.py", "@app.get('/readyz')\ndef ready(): return {'ok': True}\n".into())], false, "health-endpoints", Some("checked")),
        ("dockerfile healthcheck", vec![("package.json", EXPRESS.into()), ("Dockerfile", "FROM node:22\nHEALTHCHECK CMD curl -f http://localhost:3000/health\n".into()), ("src/index.ts", "export {};\n".into())], false, "health-endpoints", Some("checked")),
        ("missing health endpoint", vec![("package.json", EXPRESS.into()), ("src/index.ts", "app.get('/users', (_req, res) => res.json([]));\n".into())], false, "health-endpoints", Some("failing")),
        ("structured logger pino", vec![("package.json", r#"{"dependencies":{"express":"5.0.0","pino":"9.0.0"}}"#.into()), ("src/index.ts", "export {};\n".into())], false, "structured-logging", Some("checked")),
        ("structured logger structlog", vec![("requirements.txt", "fastapi\nstructlog\n".into()), ("app/main.py", "from fastapi import FastAPI\n".into())], false, "structured-logging", Some("checked")),
        ("unstructured logging only", vec![("package.json", EXPRESS.into()), ("src/index.ts", "console.log('boot');\n".into())], false, "structured-logging", Some("failing")),
        ("wrangler", vec![("wrangler.toml", "name = \"x\"\n".into())], false, "infrastructure-as-code", Some("checked")),
        ("containerfile iac", vec![("package.json", EXPRESS.into()), ("Containerfile", "FROM node:22\n".into())], false, "infrastructure-as-code", Some("checked")),
        ("no iac", vec![("package.json", REACT.into())], false, "infrastructure-as-code", Some("failing")),
        ("readme runs", vec![("package.json", REACT.into()), ("README.md", "```\nnpm install\nnpm run dev\n```\n".into())], false, "readme-runs", Some("checked")),
        ("readme with an indented code block", vec![("package.json", REACT.into()), ("README.md", "# App\n\nRun it:\n\n    npm install\n    npm run dev\n".into())], false, "readme-runs", Some("checked")),
        ("gitlab inline script list", vec![("package.json", REACT.into()), (".gitlab-ci.yml", "test:\n  script: [npm ci, npm test]\n".into())], false, "ci-runs-tests", Some("checked")),
        ("a comma inside a quoted list entry", vec![("package.json", REACT.into()), (".gitlab-ci.yml", "notes:\n  script: ['echo \"Next steps, npm test\"']\n".into())], false, "ci-runs-tests", Some("failing")),
        ("an apostrophe in a plain list entry", vec![("package.json", REACT.into()), (".gitlab-ci.yml", "test:\n  script: [echo it's fine, npm test]\n".into())], false, "ci-runs-tests", Some("checked")),
        ("a list quote that never closes", vec![("package.json", REACT.into()), (".gitlab-ci.yml", "test:\n  script: ['echo hi, npm run build]\n".into())], false, "ci-runs-tests", None),
        ("a test command inside a list quote that never closes", vec![("package.json", REACT.into()), (".gitlab-ci.yml", "test:\n  script: ['echo hi && npm test]\n".into())], false, "ci-runs-tests", None),
        ("notes with a licence and a gitignore", vec![("README.md", "# Notes\n".into()), ("LICENSE", "MIT\n".into()), (".gitignore", "*.tmp\n".into())], false, "ci-runs-tests", None),
        ("a script named like a licence is source", vec![("README.md", "# Tool\n".into()), ("LICENSE", "MIT\n".into()), ("license_check.py", "print(1)\n".into())], false, "ci-runs-tests", Some("failing")),
        ("notes with a photo in capitals", vec![("README.md", "# Notes\n".into()), ("trip/IMG_0001.JPG", "x".into())], false, "ci-runs-tests", None),
        ("notes with split licences", vec![("README.md", "# Notes\n".into()), ("LICENSE-MIT", "MIT\n".into()), ("LICENSE-APACHE", "Apache\n".into()), ("COPYING.LESSER", "LGPL\n".into())], false, "ci-runs-tests", None),
        ("readme names a missing script", vec![("package.json", REACT.into()), ("README.md", "```\nnpm install\nnpm run start:prod\n```\n".into())], false, "readme-runs", Some("failing")),
        ("giant file", vec![("src/big.ts", big.clone())], false, "no-giant-files", Some("failing")),
        ("giant fixture", vec![("tests/fixtures/big.ts", big), ("src/a.ts", "export {};\n".into())], false, "no-giant-files", Some("checked")),
        ("down migration", vec![("db/migrations/001_users.up.sql", "create table u();\n".into()), ("db/migrations/001_users.down.sql", "drop table u;\n".into())], false, "reversible-migrations", Some("checked")),
        ("no down migration", vec![("db/migrations/001_users.up.sql", "create table u();\n".into())], false, "reversible-migrations", Some("failing")),
        ("alembic upgrade and downgrade", vec![("alembic/versions/001_users.py", "def upgrade():\n    op.create_table('users')\n\ndef downgrade():\n    op.drop_table('users')\n".into())], false, "reversible-migrations", Some("checked")),
        ("alembic stub downgrade", vec![("alembic/versions/001_users.py", "def upgrade():\n    op.create_table('users')\n\ndef downgrade():\n    pass\n".into())], false, "reversible-migrations", Some("failing")),
        ("alembic missing downgrade", vec![("alembic/versions/001_users.py", "def upgrade():\n    op.create_table('users')\n".into())], false, "reversible-migrations", Some("failing")),
        ("prisma", vec![("prisma/migrations/1_init/migration.sql", "create table u();\n".into())], false, "reversible-migrations", None),
    ];
    let tmp = std::env::temp_dir().join(format!("platypus-foundations-{}", std::process::id()));
    let mut failures = Vec::new();
    for (i, (name, files, tracked, id, want)) in cases.iter().enumerate() {
        let dir = tmp.join(format!("case-{i}"));
        for (path, body) in files {
            let p = dir.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, body).unwrap();
        }
        if *tracked {
            git(&dir, &["init", "-q"]);
            git(&dir, &["add", "-A"]);
        }
        let got = foundations(&dir);
        let state = got["items"].get(*id).and_then(Value::as_str);
        if state != *want {
            failures.push(format!(
                "{name}: {id} = {state:?}, want {want:?} ({})",
                got["items"]
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_subfolder_is_judged_with_its_repository() {
    // Catches: a subfolder run failing CI and dependency scanning that live
    // at the repository's top, or judging the top's README as its own.
    let dir =
        std::env::temp_dir().join(format!("platypus-foundations-sub-{}", std::process::id()));
    for (path, body) in [
        (".github/workflows/ci.yml", WORKFLOW_TESTS),
        (".github/dependabot.yml", "version: 2\n"),
        ("README.md", "```\nnpm install\nnpm run dev\n```\n"),
        ("frontend/package.json", REACT),
        ("frontend/src/main.ts", "export {};\n"),
    ] {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
    git(&dir, &["init", "-q"]);
    let got = foundations(&dir.join("frontend"));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(got["items"]["ci-runs-tests"], "checked", "{got}");
    assert_eq!(got["items"]["dependency-scanning"], "checked", "{got}");
    assert!(got["items"].get("readme-runs").is_none(), "{got}");
}

#[test]
fn an_empty_folder_claims_nothing() {
    // Catches: an empty project crashing the verb or reporting vacuous passes.
    let dir = std::env::temp_dir().join(format!(
        "platypus-foundations-empty-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let got = foundations(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(got, serde_json::json!({ "items": {}, "next": null }));
}

#[test]
fn a_capped_walk_proves_no_absence_pass_or_fail() {
    let dir =
        std::env::temp_dir().join(format!("platypus-foundations-cap-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("notes")).unwrap();
    std::fs::write(dir.join("package.json"), EXPRESS).unwrap();
    for i in 0..20_001 {
        std::fs::write(dir.join(format!("notes/{i}.txt")), "").unwrap();
    }
    let got = foundations(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    for id in ["health-endpoints", "error-tracking", "structured-logging"] {
        assert_eq!(got["items"].get(id), None, "{id}: {}", got["items"]);
    }
}

/// A registry that knows `react` (latest 19) and nothing else.
fn fake_registry() -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut buf = [0u8; 2048];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let (status, body) = if req.starts_with("GET /-/package/react/dist-tags ") {
                ("200 OK", r#"{"latest":"19.1.0"}"#)
            } else {
                ("404 Not Found", r#"{"error":"Not found"}"#)
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    format!("http://{addr}")
}

#[test]
fn the_registry_settles_invented_and_far_behind_packages() {
    // Catches an invented name passing, a private scoped one failing, and a
    // dependency three majors behind called current.
    let root = std::env::temp_dir().join(format!(
        "platypus-foundations-registry-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "-q"]);
    std::fs::write(
        root.join("package.json"),
        r#"{"dependencies":{"react":"^16.8.0","@acme/ui":"^1.0.0","zz-not-a-real-pkg":"^1.0.0"}}"#,
    )
    .unwrap();
    let registry = fake_registry();
    let v = foundations_with(&root, &registry);
    assert_eq!(v["items"]["real-packages"], "failing", "{v}");
    assert_eq!(v["items"]["current-dependencies"], "failing", "{v}");
    std::fs::write(root.join("package.json"), r#"{"dependencies":{"react":"^18.0.0","@acme/ui":"^1.0.0"}}"#).unwrap();
    let v = foundations_with(&root, &registry);
    assert_eq!(v["items"]["real-packages"], "checked", "{v}");
    assert_eq!(v["items"]["current-dependencies"], "checked", "{v}");
    // Nothing answering: neither is claimed.
    std::fs::write(root.join("package.json"), r#"{"dependencies":{"vite":"^5.0.0"}}"#).unwrap();
    let v = foundations(&root);
    let _ = std::fs::remove_dir_all(&root);
    assert!(v["items"].get("real-packages").is_none(), "{v}");
    assert!(v["items"].get("current-dependencies").is_none(), "{v}");
}

#[test]
fn the_deployed_site_is_found_in_committed_files_and_kept_for_a_day() {
    // Catches: the outside checks asking a host that isn't the product's
    // (a code host), sending anything with no site named, or asking the
    // network again within a day instead of keeping the last answers.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    for (name, homepage, cached_host, want) in [
        ("own", Some("https://acme.dev/"), "acme.dev", true),
        ("codehost", Some("https://github.com/acme/app"), "github.com", false),
        ("none", None, "acme.dev", false),
        ("untracked", Some("https://acme.dev/"), "acme.dev", false),
    ] {
        let dir = std::env::temp_dir()
            .join(format!("platypus-foundations-site-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pkg = match homepage {
            Some(h) => format!(r#"{{"homepage":"{h}","dependencies":{{"react":"19.0.0"}}}}"#),
            None => REACT.to_string(),
        };
        std::fs::write(dir.join("package.json"), pkg).unwrap();
        git(&dir, &["init", "-q"]);
        // Only a committed file names the site.
        if name != "untracked" {
            git(&dir, &["add", "package.json"]);
        }
        let home = dir.parent().unwrap().join(format!("{}-home", dir.file_name().unwrap().to_string_lossy()));
        std::fs::create_dir_all(&home).unwrap();
        let key = dir.canonicalize().unwrap().to_string_lossy().into_owned();
        let cache = serde_json::json!({ key: { "host": cached_host, "probed": now - 60, "items": {
            "https-enforced": { "state": "checked", "at": now - 60 },
            "security-txt": { "state": "failing", "at": now - 60 },
        } } });
        std::fs::write(home.join("foundations-site.json"), cache.to_string()).unwrap();
        let got = foundations(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        if want {
            assert_eq!(got["items"]["https-enforced"], "checked", "{name}: {got}");
            assert_eq!(got["items"]["security-txt"], "failing", "{name}: {got}");
        } else {
            assert!(got["items"].get("https-enforced").is_none(), "{name}: {got}");
        }
    }
}
