import { test, expect, type Page } from '@playwright/test';
import { execFileSync } from 'child_process';
import { writeFileSync } from 'fs';
import { setupInBrowser, importInBrowser, templateInBrowser } from '../normal/fixture';
import { openSubscription, saveAndCopy } from '../normal/subscription-helpers';
import { coreCheck, sha } from '../normal/forward-checks';

type PortBinding = { HostIp: string; HostPort: string };

type ComposeBindings = {
  id: string;
  image: string;
  project: string;
  published: Record<string, PortBinding[] | null>;
  configured: Record<string, PortBinding[] | null>;
  mounts: { Type: string; Name?: string; Destination: string; RW: boolean }[];
};

function runtimeIdentity(container: string, project: string) {
  const format = '{"id":{{json .Id}},"image":{{json .Image}},' +
    '"project":{{json (index .Config.Labels "com.docker.compose.project")}},' +
    '"published":{{json .NetworkSettings.Ports}},"configured":{{json .HostConfig.PortBindings}},' +
    '"mounts":{{json .Mounts}}}';
  const bindings: ComposeBindings = JSON.parse(execFileSync('docker', [
    'inspect', container, '--format', format,
  ], { encoding: 'utf8', timeout: 10_000 }));
  expect(bindings.id).toMatch(/^[0-9a-f]{64}$/);
  expect(bindings.id.startsWith(container)).toBe(true);
  expect(bindings.image, 'immutable image ID').toMatch(/^sha256:[0-9a-f]{64}$/);
  expect(bindings.project, 'container belongs to this isolated Compose project').toBe(project);
  const ports = bindings.published['8080/tcp'] ?? [];
  expect(ports, 'one loopback port for the API and Web app').toEqual([
    { HostIp: '127.0.0.1', HostPort: expect.stringMatching(/^[1-9][0-9]*$/) },
  ]);
  expect(bindings.configured['8080/tcp'], 'the host port must survive a restart').toEqual(ports);
  const data = bindings.mounts.filter(mount => mount.Destination === '/app/data');
  expect(data, 'writable named volume for persistent application state').toEqual([
    expect.objectContaining({ Type: 'volume', Name: `${project}_deve-sub-data`, RW: true }),
  ]);
  const hashes = execFileSync('docker', [
    'exec', bindings.id, 'sha256sum', '/app/deve-sub', '/app/web/dist/index.html',
  ], { encoding: 'utf8', timeout: 10_000 }).trim().split('\n');
  expect(hashes).toEqual([
    expect.stringMatching(/^[0-9a-f]{64}  \/app\/deve-sub$/),
    expect.stringMatching(/^[0-9a-f]{64}  \/app\/web\/dist\/index\.html$/),
  ]);
  const [binaryHash, webIndexHash] = hashes.map(line => line.split(' ')[0]);
  return {
    container: bindings.id, image: bindings.image, project, volume: data[0].Name,
    baseURL: `http://127.0.0.1:${ports[0].HostPort}/`, binaryHash, webIndexHash,
  };
}

async function expectServedIndex(page: Page, hash: string) {
  const index = await page.request.get('/', { maxRedirects: 0 });
  expect(index.status()).toBe(200);
  expect(sha(await index.body()), 'served Web index must match the selected container').toBe(hash);
}

async function deliveredContent(page: Page, url: string, base: string) {
  expect(new URL(url).origin, 'subscription must use the isolated origin').toBe(new URL(base).origin);
  const response = await page.request.get(url, { maxRedirects: 0 });
  expect(response.status()).toBe(200);
  return await response.text();
}

test('isolated Compose runtime pairs native binary Web assets and persistent volume', async ({ page, baseURL }, info) => {
  const candidate = process.env.DEVE_SUB_RUNTIME_CONTAINER ?? '';
  const project = process.env.DEVE_SUB_RUNTIME_PROJECT ?? '';
  expect(candidate, 'isolated container ID required').toMatch(/^[0-9a-f]{12,64}$/);
  expect(project, 'isolated Compose project required').toMatch(/^[a-z0-9][a-z0-9_-]*$/);
  const runtime = runtimeIdentity(candidate, project);
  const { container } = runtime;
  expect(baseURL && new URL(baseURL).href, 'browser must use the selected container port').toBe(runtime.baseURL);
  expect(execFileSync('docker', ['exec', container, 'id', '-u'], { encoding: 'utf8', timeout: 10_000 }).trim()).toBe('1000');
  await expectServedIndex(page, runtime.webIndexHash);
  await setupInBrowser(page);
  await importInBrowser(page, 'proxies:\n  - {name: Runtime-SOCKS, type: socks5, server: 192.0.2.31, port: 1080}\n  - {name: Runtime-HTTPS, type: http, server: 2001:db8::31, port: 8443, tls: true, sni: certificate.example, skip-cert-verify: false}');
  const nodes = (await (await page.request.get('/api/v1/nodes')).json()).nodes;
  expect(nodes).toHaveLength(2);
  const template = await templateInBrowser(page, 'runtime-template', { mode: 'fixed', nodeIds: nodes.map((n: any) => n.id) });
  const deliveries: { profile: string; url: string; digest: string }[] = [];
  const validators: object[] = [];
  for (const profile of ['json', 'mihomo', 'sing-box', 'xray', 'v2ray']) {
    await openSubscription(page, `runtime-${profile}`, template.id, profile);
    const url = await saveAndCopy(page);
    const content = await deliveredContent(page, url, runtime.baseURL);
    if (profile === 'json') {
      const output = JSON.parse(content);
      expect(output.map((n: any) => n.id).sort()).toEqual(nodes.map((n: any) => n.id).sort());
      expect(output.find((n: any) => n.display_name === 'Runtime-HTTPS').tls).toMatchObject({ enabled: true, server_name: 'certificate.example', skip_cert_verify: false });
    }
    validators.push({ profile, ...coreCheck(profile, content, `delivered-${profile}`, info) });
    deliveries.push({ profile, url, digest: sha(content) });
  }
  execFileSync('docker', ['restart', container], { timeout: 30_000, stdio: 'pipe' });
  await expect.poll(async () => {
    try { return (await page.request.get('/health/ready', { timeout: 1000, maxRedirects: 0 })).status(); } catch { return 0; }
  }, { timeout: 30000 }).toBe(200);
  await page.reload(); await expect(page.locator('main')).toBeVisible();
  for (const delivered of deliveries) {
    expect(sha(await deliveredContent(page, delivered.url, runtime.baseURL))).toBe(delivered.digest);
  }
  expect(runtimeIdentity(container, project)).toEqual(runtime);
  await expectServedIndex(page, runtime.webIndexHash);
  await page.screenshot({ path: info.outputPath('compose-after-restart.png'), fullPage: true });
  writeFileSync(info.outputPath('compose-proof.json'), JSON.stringify({
    status: 'PASS', at: new Date().toISOString(), ...runtime, uid: 1000,
    preseeded: false, validators, persistentVolumeRestart: 'PASS',
  }, null, 2));
});
