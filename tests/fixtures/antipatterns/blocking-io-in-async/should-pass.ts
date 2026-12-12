import fs from 'node:fs/promises';
import { readFileSync } from 'node:fs';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import crypto from 'node:crypto';

const execFileAsync = promisify(execFile);
const scryptAsync = promisify(crypto.scrypt);

// Synchronous read at module startup (outside async handler) is fine
const bootConfig = readFileSync('/etc/app/config.json', 'utf8');

export async function loadManifest(path: string) {
  return fs.readFile(path, 'utf8');
}

export async function runGitHash() {
  const { stdout } = await execFileAsync('git', ['rev-parse', 'HEAD']);
  return stdout.trim();
}

export async function hashPassword(password: string, salt: string) {
  return scryptAsync(password, salt, 64);
}

export function getBootConfig() {
  return bootConfig;
}
