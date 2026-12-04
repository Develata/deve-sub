import type { Route } from '@playwright/test';
import { test, expect, createTemplate, importNodes, navigate, templateYaml } from './fixture';

const subscriptions = /^长期订阅$|^Subscriptions$/;
const add = /^添加订阅$|^Add Subscription$/;
const save = /^保存$|^Save$/;
const catalog = '**/api/v1/templates?limit=100*';

test('FUNC-SUB-TEMPLATE-EMPTY a successful empty catalog guides the user', async ({ page }) => {
  await navigate(page, subscriptions);
  await page.getByRole('button', { name: add }).click();
  const modal = page.getByRole('dialog', { name: add });
  await expect(modal.getByRole('status')).toContainText(/请先创建模板|Create a template first/);
  await expect(modal.getByRole('button', { name: save })).toBeDisabled();
  await expect(modal.getByRole('button', { name: /^重试$|^Retry$/ })).toHaveCount(0);
});

test('FUNC-SUB-TEMPLATE-RETRY a partial catalog cannot submit and retries preserve the draft', async ({ api, page }) => {
  await importNodes(api, 1);
  const first = await createTemplate(api);
  const added = await api.post('/api/v1/templates', {
    data: { name: 'Later template', spec_yaml: templateYaml('Later template') },
  });
  expect(added.status()).toBe(201);
  const second = (await added.json()).template;
  let firstPages = 0;
  let later: Route | undefined;
  let retrying = false;
  await page.route(catalog, async route => {
    if (!new URL(route.request().url()).searchParams.has('cursor')) {
      firstPages++;
      await route.fulfill({ json: { templates: [first], next_cursor: first.id } });
    } else if (retrying) {
      await route.fulfill({ json: { templates: [second], next_cursor: null } });
    } else {
      later = route;
    }
  });

  await navigate(page, subscriptions);
  await page.getByRole('button', { name: add }).click();
  const modal = page.getByRole('dialog', { name: add });
  const submit = modal.getByRole('button', { name: save });
  const template = modal.locator('#subscription-template');
  await expect.poll(() => later !== undefined).toBeTruthy();
  await expect(submit).toBeDisabled();
  await expect(template).toHaveCount(0);
  await expect(modal.getByRole('status')).toContainText(/正在加载模板|Loading templates/);
  await modal.locator('#subscription-name').fill('Retry fixture');
  await modal.locator('#subscription-slug').fill('retry-fixture');

  await later!.fulfill({
    status: 503,
    json: { error: 'temporarily_unavailable', message: 'Fixture template read failed' },
  });
  await expect(modal.getByRole('alert')).toContainText('Fixture template read failed');
  await expect(submit).toBeDisabled();

  retrying = true;
  const retry = modal.getByRole('button', { name: /^重试$|^Retry$/ });
  await retry.focus();
  await page.keyboard.press('Enter');
  await expect(template.locator('option')).toHaveCount(2);
  await expect(template).toHaveValue(first.id);
  await expect(modal.locator('#subscription-name')).toHaveValue('Retry fixture');
  await expect(modal.locator('#subscription-slug')).toHaveValue('retry-fixture');
  expect(firstPages).toBe(2);

  const saved = page.waitForResponse(response =>
    response.url().endsWith('/api/v1/subscriptions') && response.request().method() === 'POST',
  );
  await submit.click();
  const response = await saved;
  expect(response.status()).toBe(201);
  expect((await response.json()).subscription.template_id).toBe(first.id);
});

test('FUNC-SUB-TEMPLATE-REOPEN closing a loading dialog isolates the next draft', async ({ api, page }) => {
  const stale = await createTemplate(api);
  const added = await api.post('/api/v1/templates', {
    data: { name: 'Current template', spec_yaml: templateYaml('Current template') },
  });
  expect(added.status()).toBe(201);
  const current = (await added.json()).template;
  let requestCount = 0;
  let held: Route | undefined;
  await page.route(catalog, async route => {
    requestCount++;
    if (requestCount === 1) {
      held = route;
    } else {
      await route.fulfill({ json: { templates: [current], next_cursor: null } });
    }
  });

  await navigate(page, subscriptions);
  const opener = page.getByRole('button', { name: add });
  await expect(page.getByText(/^暂无订阅$|^No subscriptions yet$/)).toBeVisible();
  expect(requestCount).toBe(0);
  await opener.click();
  const modal = page.getByRole('dialog', { name: add });
  await expect.poll(() => held !== undefined).toBeTruthy();
  await expect(modal.getByRole('status')).toContainText(/正在加载模板|Loading templates/);
  await page.keyboard.press('Escape');
  await expect(modal).toHaveCount(0);
  await expect(opener).toBeFocused();

  await opener.click();
  const template = modal.locator('#subscription-template');
  await expect(template).toHaveValue(current.id);
  const finished = page.waitForEvent('requestfinished', request => request === held!.request());
  await held!.fulfill({ json: { templates: [stale], next_cursor: null } });
  await finished;
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  await expect(template.locator('option')).toHaveCount(1);
  await expect(template).toHaveValue(current.id);
  expect(requestCount).toBe(2);
});
