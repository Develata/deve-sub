import type { APIRequestContext, Page, Route } from '@playwright/test';
import { test, expect, createTemplate, importNodes, navigate } from './fixture';

const subscriptions = /^长期订阅$|^Subscriptions$/;
const loadMore = /^加载更多$|^Load more$/i;
const listPath = (url: URL) => url.pathname === '/api/v1/subscriptions';

async function seedSubscription(api: APIRequestContext, templateId: string, slug: string) {
  const response = await api.post('/api/v1/subscriptions', { data: {
    name: slug, slug, template_id: templateId, profile: 'mihomo', node_selection: { mode: 'dynamic' },
  } });
  expect(response.status()).toBe(201);
  return (await response.json()).subscription;
}

async function editName(page: Page, before: string, after: string) {
  await page.getByRole('row').filter({ hasText: before })
    .getByRole('button', { name: /^编辑$|^Edit$/ }).click();
  const dialog = page.getByRole('dialog');
  await dialog.locator('#subscription-name').fill(after);
  const saved = page.waitForResponse(response => response.request().method() === 'PUT' &&
    new URL(response.url()).pathname.startsWith('/api/v1/subscriptions/'));
  await dialog.getByRole('button', { name: /^保存$|^Save$/ }).click();
  expect((await saved).ok()).toBeTruthy();
  await expect(dialog).toHaveCount(0);
}

async function finishPage(page: Page, route: Route, status: number, json: object) {
  const finished = page.waitForEvent('requestfinished', request => request === route.request());
  await route.fulfill({ status, json });
  await finished;
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
}

test('FUNC-SUB-LIST-STALE a superseded continuation cannot block or settle the new page', async ({ api, page }) => {
  await importNodes(api, 1);
  const template = await createTemplate(api);
  const original = await seedSubscription(api, template.id, 'editable-row');
  const stale = await seedSubscription(api, template.id, 'old-page-row');
  const current = await seedSubscription(api, template.id, 'new-page-row');
  const oldCursor = original.id;
  const newCursor = 'current-snapshot-cursor';
  const newRequests: Route[] = [];
  let oldRequest: Route | undefined;
  let initialReads = 0;
  await page.route(listPath, async route => {
    const cursor = new URL(route.request().url()).searchParams.get('cursor');
    if (cursor === oldCursor) {
      oldRequest = route;
    } else if (cursor === newCursor) {
      newRequests.push(route);
    } else if (++initialReads === 1) {
      await route.fulfill({ json: { subscriptions: [original], next_cursor: oldCursor } });
    } else {
      const details = await api.get(`/api/v1/subscriptions/${original.id}`);
      expect(details.ok()).toBeTruthy();
      await route.fulfill({ json: {
        subscriptions: [(await details.json()).subscription], next_cursor: newCursor,
      } });
    }
  });

  await navigate(page, subscriptions);
  const more = page.getByRole('button', { name: loadMore });
  await more.click();
  await expect.poll(() => oldRequest !== undefined).toBeTruthy();
  await editName(page, 'editable-row', 'updated-row');
  await expect(page.getByRole('row').filter({ hasText: 'updated-row' })).toHaveCount(1);
  await expect(more).toBeEnabled({ timeout: 2500 });
  await more.click();
  await expect.poll(() => newRequests.length).toBe(1);

  await finishPage(page, oldRequest!, 200, { subscriptions: [stale], next_cursor: null });
  await expect(more).toBeDisabled();
  await expect(page.getByRole('row').filter({ hasText: 'old-page-row' })).toHaveCount(0);

  await finishPage(page, newRequests[0], 503, { error: 'temporary_read', message: 'Page fixture unavailable' });
  await expect(page.getByRole('alert')).toContainText('Page fixture unavailable');
  await expect(page.getByRole('row').filter({ hasText: 'updated-row' })).toHaveCount(1);
  await more.click();
  await expect.poll(() => newRequests.length).toBe(2);
  await finishPage(page, newRequests[1], 200, { subscriptions: [current], next_cursor: null });
  await expect(page.getByRole('row').filter({ hasText: 'new-page-row' })).toHaveCount(1);
  await expect(page.getByRole('alert')).toHaveCount(0);
  await expect(more).toHaveCount(0);
});

test('FUNC-SUB-LIST-RETRY a failed post-save read retries only the list', async ({ api, page }) => {
  await importNodes(api, 1);
  const template = await createTemplate(api);
  const original = await seedSubscription(api, template.id, 'retry-row');
  if (page.viewportSize()!.width < 768) await page.setViewportSize({ width: 390, height: 420 });
  let reads = 0;
  let writes = 0;
  const pendingReads: Route[] = [];
  const unavailable = { status: 503, json: { error: 'temporary_read', message: 'List fixture unavailable' } };
  page.on('request', request => {
    if (request.method() === 'PUT' && new URL(request.url()).pathname === `/api/v1/subscriptions/${original.id}`) {
      writes++;
    }
  });
  await page.route(listPath, async route => {
    if (++reads === 2 || reads === 3) {
      pendingReads.push(route);
    } else {
      await route.continue();
    }
  });

  await navigate(page, subscriptions);
  await editName(page, 'retry-row', 'persisted-row');
  await expect.poll(() => pendingReads.length).toBe(1);
  const results = page.getByRole('region', { name: subscriptions });
  await expect(results).toBeFocused();
  await pendingReads[0].fulfill(unavailable);
  await expect(results.getByRole('alert')).toHaveText('List fixture unavailable');
  const persisted = await api.get(`/api/v1/subscriptions/${original.id}`);
  expect((await persisted.json()).subscription.name).toBe('persisted-row');

  const retry = results.getByRole('button', { name: /^重试$|^Retry$/ });
  const add = page.getByRole('button', { name: /^添加订阅$|^Add Subscription$/ });
  await expect(results).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(retry).toBeFocused();
  await page.keyboard.press('Enter');
  await expect.poll(() => pendingReads.length).toBe(2);
  await expect(retry).toHaveCount(0);
  await expect(results).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(add).toBeFocused();
  await pendingReads[1].fulfill(unavailable);
  await expect(retry).toBeVisible();
  await expect(add).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(retry).toBeFocused();
  await page.keyboard.press('Enter');
  const savedRow = results.getByRole('row').filter({ hasText: 'persisted-row' });
  await expect(savedRow).toHaveCount(1);
  await expect(page.getByText('List fixture unavailable')).toHaveCount(0);
  await expect(results).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(savedRow.getByRole('button', { name: /^复制$|^Copy$/ })).toBeFocused();
  expect(writes).toBe(1);
  expect(reads).toBe(4);
});
