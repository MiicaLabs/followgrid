// Fails the build when the English landing page loses its language rewrites.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const html = readFileSync(new URL('../dist/en/index.html', import.meta.url), 'utf8');
assert.match(html, /<html lang="en"/);
assert.doesNotMatch(html, /href="\/docs/, 'a docs link was not prefixed with /en');
assert.match(html, /data-lang="en" aria-current="page"/);
