import { test, expect } from '@playwright/test';
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'fs';
import { createServer } from 'net';
import { tmpdir } from 'os';
import { join } from 'path';
import { Servers } from '../server-lifecycle';

let root: string;
let previousTmp: string | undefined;
test.beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'deve-sub-lifecycle-test-'));
  previousTmp = process.env.TMPDIR;
  process.env.TMPDIR = root;
});
test.afterEach(() => {
  if (previousTmp === undefined) delete process.env.TMPDIR;
  else process.env.TMPDIR = previousTmp;
  rmSync(root, { recursive: true, force: true });
});

async function availablePort(): Promise<number> {
  const server = createServer();
  await new Promise<void>(resolve => server.listen(0, '127.0.0.1', resolve));
  const port = (server.address() as { port: number }).port;
  await new Promise<void>(resolve => server.close(() => resolve()));
  return port;
}

function childFixture(serve: string): string {
  test.skip(process.platform === 'win32', 'The fixture binary uses a POSIX executable script.');
  const binary = join(root, 'fixture-deve-sub');
  writeFileSync(binary, `#!/usr/bin/env node
const { existsSync, readFileSync, writeFileSync } = require('node:fs');
const { createServer } = require('node:http');
if (process.argv[2] === 'serve') {
  const { bind } = JSON.parse(readFileSync(process.argv[4], 'utf8')).server;
  const port = Number(bind.split(':').at(-1));
  const listening = () => console.log('HTTP server listening on ' + bind);
${serve}
}
`, { mode: 0o700 });
  return binary;
}

test('log setup failure removes state before a child exists', async () => {
  const logPath = join(root, 'not-a-directory');
  writeFileSync(logPath, 'fixture');
  const servers = new Servers('/unused-binary', '/unused-dist', logPath);
  await expect(servers.start(await availablePort())).rejects.toThrow();
  await servers.stop();
  expect(readdirSync(root).filter(name => name.startsWith('deve-sub-e2e-'))).toEqual([]);
});

test('migration spawn failure removes state and closes its log', async () => {
  const servers = new Servers(join(root, 'missing-binary'), '/unused-dist', join(root, 'logs'));
  await expect(servers.start(await availablePort())).rejects.toThrow('migration failed');
  await servers.stop();
  expect(readdirSync(root).filter(name => name.startsWith('deve-sub-e2e-'))).toEqual([]);
});

test('failed child startup removes its state and preserves a ready sibling', async () => {
  const failStart = join(root, 'fail-start');
  const logDirectory = join(root, 'logs');
  const binary = childFixture(`
  if (existsSync(${JSON.stringify(failStart)})) {
    console.error('fixture child refused startup');
    process.exit(23);
  }
  createServer((_request, response) => response.end('ready'))
    .listen(port, '127.0.0.1', listening);
`);
  const servers = new Servers(binary, '/unused-dist', logDirectory);
  const stateDirectories = () => readdirSync(root).filter(name => name.startsWith('deve-sub-e2e-'));

  try {
    const readyPort = await availablePort();
    await servers.start(readyPort);
    const readyState = stateDirectories();
    expect(readyState).toHaveLength(1);

    writeFileSync(failStart, '');
    const failedPort = await availablePort();
    await expect(servers.start(failedPort)).rejects.toThrow('exited before readiness: 23');
    expect(stateDirectories()).toEqual(readyState);
    expect(readFileSync(join(logDirectory, `server-${failedPort}.log`), 'utf8')).toContain('fixture child refused startup');
    const health = await fetch(`http://127.0.0.1:${readyPort}/health/live`, { signal: AbortSignal.timeout(1000) });
    expect(await health.text()).toBe('ready');
  } finally {
    await servers.stop();
  }
  expect(stateDirectories()).toEqual([]);
});

test('concurrent stops wait for the same child and cancel pending readiness', async () => {
  const probing = join(root, 'probing');
  const terminating = join(root, 'terminating');
  const release = join(root, 'release');
  const binary = childFixture(`
  createServer((_request, response) => {
    process.once('SIGTERM', () => {
      response.end('late readiness');
      writeFileSync(${JSON.stringify(terminating)}, '');
      setInterval(() => {
        if (existsSync(${JSON.stringify(release)})) process.exit(0);
      }, 10);
    });
    writeFileSync(${JSON.stringify(probing)}, '');
  }).listen(port, '127.0.0.1', listening);
`);
  const servers = new Servers(binary, '/unused-dist', join(root, 'logs'));
  const starting = servers.start(await availablePort());
  const outcome = starting.then(() => 'started', error => String(error));
  let first: Promise<void> | undefined;
  let second: Promise<void> | undefined;
  try {
    await expect.poll(() => existsSync(probing)).toBe(true);
    first = servers.stop();
    let finished = false;
    second = servers.stop().then(() => { finished = true; });
    await expect.poll(() => existsSync(terminating)).toBe(true);
    expect(finished).toBe(false);
  } finally {
    writeFileSync(release, '');
    await Promise.all([first, second, servers.stop()]);
  }
  expect(await outcome).toContain('exited before readiness');
  expect(readdirSync(root).filter(name => name.startsWith('deve-sub-e2e-'))).toEqual([]);
});

test('occupied port is rejected without adopting or stopping its owner', async () => {
  const listener = createServer();
  await new Promise<void>(resolve => listener.listen(0, '127.0.0.1', resolve));
  const port = (listener.address() as { port: number }).port;
  const servers = new Servers('/unused-binary', '/unused-dist', join(root, 'logs'));
  try {
    await expect(servers.start(port)).rejects.toThrow();
    await servers.stop();
    expect(listener.listening).toBe(true);
    expect(readdirSync(root)).toEqual([]);
  } finally {
    await new Promise<void>(resolve => listener.close(() => resolve()));
  }
});
