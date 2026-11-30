// SPDX-License-Identifier: AGPL-3.0-or-later
// A distribution retry uses the tarball prepared by the qualified release run.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { clientReleaseFiles } from './client_release_files.mjs';
import { verifyRelease } from './sign_client_release.mjs';

export function alreadyPublished(metadata, version, integrity) {
  const existing = metadata.versions?.[version];
  if (!existing) return false;
  assert.equal(existing.dist.integrity, integrity, 'published npm bytes differ from the prepared tarball');
  assert.equal(metadata['dist-tags']?.latest, version, 'another npm version has the latest tag');
  return true;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const directory = process.argv[2];
  const release = verifyRelease(directory);
  assert.equal(release.npm, true, 'the signed release must include the npm channel');
  const tarball = clientReleaseFiles(directory).at(-1);
  const integrity = 'sha512-' + createHash('sha512').update(readFileSync(tarball)).digest('base64');
  const response = await fetch('https://registry.npmjs.org/wfsim', { cache: 'no-store', signal: AbortSignal.timeout(20000) });
  if (!response.ok && response.status !== 404) throw Error('npm registry returned HTTP ' + response.status);
  if (response.status === 404 || !alreadyPublished(await response.json(), release.version, integrity)) {
    execFileSync('npm', ['publish', tarball, '--ignore-scripts', '--access', 'public', '--provenance',
      '--registry=https://registry.npmjs.org'], { stdio: 'inherit' });
  } else {
    console.log('The exact prepared tarball is already published as latest.');
  }
}
