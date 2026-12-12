import fs from 'node:fs';
import { execSync } from 'node:child_process';
import crypto from 'node:crypto';

export async function loadManifest(path: string) {
  return fs.readFileSync(path, 'utf8'); // expect: blocking-io-in-async
}

export async function runGitHash() {
  return execSync('git rev-parse HEAD').toString(); // expect: blocking-io-in-async
}

export async function hashPassword(password: string, salt: string) {
  return crypto.scryptSync(password, salt, 64); // expect: blocking-io-in-async
}
