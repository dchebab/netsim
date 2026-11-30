#!/usr/bin/env node
// Prepares the Uplink relay: creates the encryption key and prints the setup link.
// Usage: node tools/relay/setup.mjs [--site URL] [--repo owner/repo] [--issue N] [--create owner/repo]
//   --create needs the GitHub CLI (`gh`) logged in; it makes the private repo and an issue.
import os from 'node:os';
import path from 'node:path';
import { existsSync, mkdirSync, readFileSync, writeFileSync, chmodSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';

const a = process.argv.slice(2);
const opt = (n) => { const i = a.indexOf('--' + n); return i >= 0 ? a[i + 1] : undefined; };
if (a.includes('--help') || a.includes('-h')) { console.log('Usage: node setup.mjs [--site URL] [--repo owner/repo] [--issue N] [--create owner/repo]'); process.exit(0); }
const site = (opt('site') || 'https://dchebab.github.io/uplink/').replace(/#.*$/, '');
const create = opt('create');
let repo = create || opt('repo');
let issue = opt('issue');
const die = (m) => { console.error('Error: ' + m); process.exit(1); };
if (repo && !/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(repo)) die('repo must look like owner/repo');
if (issue && !/^\d+$/.test(issue)) die('issue must be a number');

// (a) key
const dir = path.join(os.homedir(), '.config', 'uplink-relay');
const keyFile = path.join(dir, 'key');
let created = false;
if (!existsSync(keyFile)) {
  mkdirSync(dir, { recursive: true, mode: 0o700 });
  writeFileSync(keyFile, randomBytes(32).toString('base64url') + '\n', { mode: 0o600 });
  created = true;
}
chmodSync(keyFile, 0o600);
const key = readFileSync(keyFile, 'utf8').trim();
if (!/^[A-Za-z0-9_-]{43}$/.test(key)) die(`${keyFile} does not hold a 43-character base64url key; delete it and run again`);
console.log(`${created ? 'Created' : 'Using existing'} key file: ${keyFile}`);

// (c) optional repo + issue
if (create) {
  const gh = (...x) => execFileSync('gh', x, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
  try {
    try { gh('repo', 'view', create); console.log(`Repo ${create} already exists, reusing it.`); }
    catch { gh('repo', 'create', create, '--private', '--description', 'Uplink assistant relay (encrypted messages only)'); console.log(`Created private repo ${create}.`); }
    if (!issue) {
      const url = gh('issue', 'create', '-R', create, '--title', 'relay', '--body', 'Encrypted relay channel. Comments here are ciphertext and are deleted automatically.');
      issue = url.split('/').pop();
      console.log(`Created issue #${issue}.`);
    }
  } catch (e) { die('gh failed: ' + String(e.stderr || e.message).trim() + '\nCheck `gh auth status`, or create the repo and issue by hand and pass --repo and --issue.'); }
}

// (b) link
if (!repo || !issue) {
  console.log('\nNo repo/issue given, so no link yet. Run again with --repo owner/repo --issue N (or --create owner/repo).');
  process.exit(0);
}
console.log(`\nSetup link (open it once in the browser you will use; treat it like a password):\n\n${site}#setup=${key}~${repo}~${issue}\n`);
console.log(`Next steps:
  1. Create a fine-grained token for ${repo} with Issues: Read and write
     (https://github.com/settings/personal-access-tokens/new).
  2. Start the relay:  RELAY_REPO=${repo} RELAY_ISSUE=${issue} RELAY_TOKEN=<token> node tools/relay/relay.mjs
     (or leave RELAY_TOKEN unset to use the token from \`gh auth login\`).
  3. Open the setup link, then File > Connect assistant and paste the same token.
  4. Register the MCP server:  claude mcp add uplink -- /path/to/netsim-mcp
See docs/ASSISTANT.md for details. Never paste the key, link or token into a chat.`);
