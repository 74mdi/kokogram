// Builds kokogram-crypto for the browser into src/lib/wasm. Needs rustc with the wasm32-unknown-unknown
// target and wasm-bindgen-cli 0.2.130 (the version the crate pins).
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const web = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const root = resolve(web, '..');
const out = resolve(web, 'src/lib/wasm');
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: 'inherit' });

run('cargo', ['build', '-p', 'kokogram-crypto', '--features', 'wasm', '--target', 'wasm32-unknown-unknown', '--release', '--locked']);
mkdirSync(out, { recursive: true });
run('wasm-bindgen', ['target/wasm32-unknown-unknown/release/kokogram_crypto.wasm', '--target', 'web', '--out-dir', out]);
