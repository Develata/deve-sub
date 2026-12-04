import { test, expect, navigate, templateYaml, importNodes } from './fixture';

test('FUNC-PAGINATION sources, templates and subscriptions remain reachable beyond the first page', async ({ api, page }) => {
  await importNodes(api, 1);
  const sourcesLabel = /^订阅源$|^Sources$/;
  const loadMore = page.getByRole('button', { name: /加载更多|Load more/i });
  const templates: string[] = [];
  const fixtureName = (i: number) => `Fixture-${String(i).padStart(2, '0')}`;
  const addTemplate = async (i: number) => {
    const name = fixtureName(i);
    const response = await api.post('/api/v1/templates', { data: { name, spec_yaml: templateYaml(name) } });
    expect(response.status()).toBe(201);
    templates.push((await response.json()).template.id);
  };
  const addSubscription = async (i: number) => {
    const name = fixtureName(i);
    expect((await api.post('/api/v1/subscriptions', { data: { name, slug: `fixture-${i}`, template_id: templates[0], profile: 'mihomo', node_selection: { mode: 'dynamic' } } })).status()).toBe(201);
  };
  const addSource = async (i: number) => {
    expect((await api.post('/api/v1/sources', {
      data: { name: fixtureName(i), source_type: 'uri_list', url: `https://source-${i}.example.com/sub` },
    })).status()).toBe(201);
  };
  for (let i = 0; i < 50; i++) {
    await addTemplate(i);
    await addSubscription(i);
    if (i < 20) await addSource(i);
  }
  const catalogs = [/^模板$|^Templates$/, /^长期订阅$|^Subscriptions$/] as const;
  for (const [label, count] of [[sourcesLabel, 20], [catalogs[0], 50], [catalogs[1], 50]] as const) {
    await navigate(page, label);
    await expect(page.locator('tbody tr')).toHaveCount(count);
    await expect(loadMore).toHaveCount(0);
  }
  await addSource(20);
  await addTemplate(50);
  await addSubscription(50);
  for (const [label, count] of [[sourcesLabel, 21], [catalogs[0], 51], [catalogs[1], 51]] as const) {
    await navigate(page, label);
    await loadMore.click();
    await expect(page.locator('tbody tr')).toHaveCount(count);
    await expect(loadMore).toHaveCount(0);
  }

  const templateRequests: URL[] = [];
  page.on('request', request => {
    const url = new URL(request.url());
    if (url.pathname === '/api/v1/templates' && url.searchParams.get('limit') === '100') {
      templateRequests.push(url);
    }
  });
  for (let i = 51; i < 100; i++) await addTemplate(i);
  for (const optionCount of [100, 101]) {
    if (optionCount === 101) await addTemplate(100);
    templateRequests.length = 0;
    await navigate(page, catalogs[1]);
    await page.getByRole('button', { name: /^添加订阅$|^Add Subscription$/ }).click();
    const options = page.getByRole('dialog').locator('select').first().locator('option');
    await expect(options).toHaveCount(optionCount);
    const ids = await options.evaluateAll(elements => elements.map(element => (element as HTMLOptionElement).value));
    expect(ids.sort()).toEqual([...templates].sort());
    expect(templateRequests.map(url => url.searchParams.has('cursor'))).toEqual(
      optionCount === 100 ? [false] : [false, true],
    );
  }
});

test('FUNC-SOURCE-JOBS overlapping refreshes retain independent state and failure recovery', async ({ api, page }) => {
  const ids: string[] = [];
  for (const name of ['Source-A', 'Source-B']) {
    const r = await api.post('/api/v1/sources', { data: { name, source_type: 'uri_list', url: 'https://example.com/sub' } });
    expect(r.status()).toBe(201); ids.push((await r.json()).source.id);
  }
  let finishA = false;
  let finishB = false;
  for (const [i, id] of ids.entries()) {
    await page.route(`**/api/v1/sources/${id}/refresh`, route => route.fulfill({ status: 202, contentType: 'application/json', body: JSON.stringify({ job_id: `fixture-job-${i}`, source_id: id, status: 'running' }) }));
  }
  // Only job transport is controlled; real UI state and source lists are used.
  await page.route('**/api/v1/sources/refresh-jobs/*', route => {
    const a = route.request().url().endsWith('0');
    const done = a ? finishA : finishB;
    return route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({
      id: a ? 'fixture-job-0' : 'fixture-job-1', source_id: ids[a ? 0 : 1], status: done ? (a ? 'completed' : 'failed') : 'running',
      phase: 'fetching', started_at: '2026-01-01T00:00:00Z', duplicate_nodes: 0, new_nodes: 0, reactivated_nodes: 0, missing_nodes: 0, not_modified: false,
      error_message: done && !a ? 'Fixture refresh failure' : null,
    }) });
  });
  await navigate(page, /^订阅源$|^Sources$/);
  const a = page.locator('tr').filter({ hasText: 'Source-A' });
  const b = page.locator('tr').filter({ hasText: 'Source-B' });
  await a.getByRole('button', { name: /^刷新$|^Refresh$/ }).click();
  await b.getByRole('button', { name: /^刷新$|^Refresh$/ }).click();
  await expect(a.getByRole('button', { name: /加载|Loading/ })).toBeDisabled();
  await expect(b.getByRole('button', { name: /加载|Loading/ })).toBeDisabled();
  finishA = true;
  await expect(a.getByRole('button', { name: /^刷新$|^Refresh$/ })).toBeEnabled();
  await expect(b.getByRole('button', { name: /加载|Loading/ })).toBeDisabled();
  finishB = true;
  await expect(page.getByRole('status')).toContainText('Fixture refresh failure');
  await expect(b.getByRole('button', { name: /^刷新$|^Refresh$/ })).toBeEnabled();
  await expect(page.locator('tbody tr')).toHaveCount(2);
});

test('FUNC-REQUEST-TIMEOUT a stalled request releases the UI after the deadline', async ({ api, page }) => {
  await api.get('/api/v1/auth/me');
  await page.route('**/api/v1/nodes?*', async () => { /* Keep transport pending until the real AbortSignal fires. */ });
  await navigate(page, /^节点管理$|^Nodes$/);
  await expect(page.locator('main')).toContainText(/TimeoutError|AbortError|aborted/i, { timeout: 40_000 });
});
