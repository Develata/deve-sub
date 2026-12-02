import { type Locator, type Page } from '@playwright/test';
import { test, expect } from '../fixtures/auth';

const pageErrors = new WeakMap<Page, string[]>();

test.beforeEach(({ page }) => {
  const errors: string[] = [];
  pageErrors.set(page, errors);
  page.on('pageerror', error => errors.push(error.message));
});

test.afterEach(({ page }) => {
  expect(pageErrors.get(page)).toEqual([]);
});

function navigation(page: Page) {
  const sidebar = page.locator('aside');
  return {
    sidebar,
    menu: page.locator('button[aria-label="Menu"]'),
    nav: sidebar.locator('nav'),
    logout: sidebar.getByRole('button', { name: /退出登录|Log\s*out/i }),
    workspace: page.locator('main'),
  };
}

const scrollY = (page: Page) => page.evaluate(() => window.scrollY);

async function wheelOver(page: Page, x: number, y: number, dy: number) {
  await page.mouse.move(x, y);
  await page.mouse.wheel(0, dy);
  await page.evaluate(() => new Promise<void>(done =>
    requestAnimationFrame(() => requestAnimationFrame(() => done())),
  ));
}

async function expectLogoutVisible(logout: Locator, height: number) {
  await expect(logout).toBeInViewport({ ratio: 1 });
  const bounds = (await logout.boundingBox())!;
  expect(bounds.height).toBe(44);
  expect(bounds.y + bounds.height).toBeLessThanOrEqual(height - 16);
  expect(await logout.evaluate(button => {
    const { x, y, width, height } = button.getBoundingClientRect();
    return button.contains(document.elementFromPoint(x + width / 2, y + height / 2));
  })).toBe(true);
}

test('UI-010: short drawer scrolls independently and logout releases the shell', async ({ authedPage: page }, info) => {
  await page.setViewportSize({ width: 390, height: 420 });
  const { menu, sidebar, nav, logout, workspace } = navigation(page);
  await wheelOver(page, 330, 230, 120);
  await expect.poll(() => scrollY(page)).toBeGreaterThan(0);
  const backgroundPosition = await scrollY(page);
  await menu.click();
  await page.screenshot({ path: info.outputPath('short-open.png') });
  await expect(sidebar).toHaveCSS('height', '420px');
  await expect(sidebar).toHaveCSS('width', '224px');
  expect(await scrollY(page)).toBe(backgroundPosition);
  expect(await workspace.evaluate(el => el.closest('[inert]') !== null)).toBe(true);
  await expectLogoutVisible(logout, 420);
  const brand = sidebar.getByText('Deve Sub', { exact: true });
  const brandBefore = await brand.boundingBox();
  const logoutBefore = await logout.boundingBox();

  await wheelOver(page, 120, 210, 1000);
  await expect.poll(() => nav.evaluate(el => el.scrollTop)).toBeGreaterThan(0);
  const navAtBottom = await nav.evaluate(el => el.scrollTop);
  expect(navAtBottom).toBe(await nav.evaluate(el => el.scrollHeight - el.clientHeight));
  await wheelOver(page, 120, 210, 600);
  await wheelOver(page, 330, 210, 600);
  expect(await scrollY(page)).toBe(backgroundPosition);
  expect(await brand.boundingBox()).toEqual(brandBefore);
  expect(await logout.boundingBox()).toEqual(logoutBefore);
  await expectLogoutVisible(logout, 420);
  await page.screenshot({ path: info.outputPath('short-scrolled.png') });

  await page.mouse.click(330, 210);
  await expect(sidebar).toBeHidden();
  expect(await workspace.evaluate(el => el.closest('[inert]') === null)).toBe(true);
  expect(await scrollY(page)).toBe(backgroundPosition);
  await wheelOver(page, 330, 210, 120);
  await expect.poll(() => scrollY(page)).toBeGreaterThan(backgroundPosition);

  await menu.click();
  await expectLogoutVisible(logout, 420);
  await logout.click();
  await expect(page.getByRole('heading', { name: /登录 Deve Sub|Sign in to Deve Sub/ })).toBeVisible();
  await expect(page.locator('html')).not.toHaveCSS('overflow-y', 'hidden');
  await page.locator('input[type="text"]').first().fill('admin');
  await page.locator('input[type="password"]').fill('TestPassword12345');
  await page.getByRole('button', { name: /^(登录|Login)$/ }).click();
  await expect(menu).toHaveAttribute('aria-expanded', 'false');
  await expect(sidebar).toBeHidden();
  await expect(workspace).toBeVisible();
});

test('UI-010: the short drawer focuses the current item, wraps Tab, and returns focus on Escape', async ({ authedPage: page }, info) => {
  await page.setViewportSize({ width: 390, height: 420 });
  const { menu, sidebar, nav, logout } = navigation(page);
  await menu.click();
  await nav.getByRole('button', { name: /长期订阅|Subscriptions/ }).click();
  await expect(sidebar).toBeHidden();
  await expect(page.locator('main table')).toBeVisible();

  await menu.focus();
  await page.keyboard.press('Enter');
  await expect(nav.getByRole('button', { name: /长期订阅|Subscriptions/ })).toBeFocused();
  const controlled = await menu.getAttribute('aria-controls');
  expect(controlled).toBeTruthy();
  await expect(sidebar).toHaveAttribute('id', controlled!);
  await expect(menu).toHaveAttribute('aria-expanded', 'true');
  for (const name of [/^用户$|^Users$/, /审计日志|Audit Log/, /^设置$|^Settings$/]) {
    await page.keyboard.press('Tab');
    await expect(nav.getByRole('button', { name })).toBeFocused();
  }
  await page.screenshot({ path: info.outputPath('short-keyboard-settings.png') });
  await page.keyboard.press('Tab');
  await expect(logout).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(nav.getByRole('button').first()).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(logout).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(sidebar).toBeHidden();
  await expect(menu).toHaveAttribute('aria-expanded', 'false');
  await expect(menu).toBeFocused();
  await expect(menu).toHaveCSS('outline-style', 'solid');
  await page.screenshot({ path: info.outputPath('short-escape-focus.png') });
});

test('UI-010: 767 to 768 and back preserves the page, scroll and applicable focus', async ({ authedPage: page }, info) => {
  await page.setViewportSize({ width: 767, height: 420 });
  const { menu, sidebar, nav, workspace } = navigation(page);
  const settings = nav.getByRole('button', { name: /^设置$|^Settings$/ });
  await menu.click();
  await settings.click();
  await expect(sidebar).toBeHidden();
  await expect(workspace.getByRole('heading', { name: /^主题$|^Theme$/ })).toBeVisible();
  await wheelOver(page, 620, 220, 120);
  await expect.poll(() => scrollY(page)).toBeGreaterThan(0);
  const backgroundPosition = await scrollY(page);
  await menu.click();
  await settings.focus();
  await page.setViewportSize({ width: 768, height: 420 });
  await expect(sidebar).toHaveCSS('position', 'static');
  expect((await workspace.boundingBox())!.x).toBe(224);
  await expect(menu).toBeHidden();
  await expect(sidebar).not.toHaveAttribute('aria-modal', 'true');
  await expect(page.locator('html')).not.toHaveCSS('overflow-y', 'hidden');
  expect(await page.evaluate(() => Boolean(document.elementFromPoint(620, 210)?.closest('main')))).toBe(true);
  expect(await workspace.evaluate(el => el.closest('[inert]') === null)).toBe(true);
  await expect(settings).toBeFocused();
  expect(await scrollY(page)).toBe(backgroundPosition);
  await expect(workspace.getByRole('heading', { name: /^主题$|^Theme$/ })).toBeVisible();
  await page.screenshot({ path: info.outputPath('breakpoint-768.png') });

  await page.setViewportSize({ width: 767, height: 420 });
  await expect(sidebar).toBeHidden();
  await expect(menu).toHaveAttribute('aria-expanded', 'false');
  await expect(menu).toBeFocused();
  expect(await scrollY(page)).toBe(backgroundPosition);
  await page.screenshot({ path: info.outputPath('breakpoint-767.png') });
  await menu.click();
  await expect(settings).toBeFocused();
  await page.keyboard.press('Escape');

  await expect(menu).toBeFocused();
  await page.setViewportSize({ width: 768, height: 420 });
  await expect(settings).toBeFocused();
  expect(await scrollY(page)).toBe(backgroundPosition);
  const language = page.getByRole('button', { name: 'EN', exact: true });
  await language.focus();
  await page.setViewportSize({ width: 767, height: 420 });
  await expect(language).toBeFocused();
  await expect(sidebar).toBeHidden();
});

for (const start of ['focused menu', 'open drawer'] as const) {
  test(`UI-010: ${start} expands at a deep scroll position without moving the workspace`, async ({ authedPage: page }) => {
    await page.setViewportSize({ width: 767, height: 360 });
    const { menu, nav, workspace } = navigation(page);
    const settings = nav.getByRole('button', { name: /^设置$|^Settings$/ });
    await menu.click();
    await settings.click();
    await expect(workspace.getByRole('heading', { name: /^主题$|^Theme$/ })).toBeVisible();
    await page.evaluate(() => window.scrollTo(0, 470));
    await expect.poll(() => scrollY(page)).toBeGreaterThan(420);
    const position = await scrollY(page);

    if (start === 'open drawer') {
      await menu.click();
      await expect(settings).toBeFocused();
    } else {
      await menu.focus();
    }
    await page.setViewportSize({ width: 768, height: 360 });
    await expect(menu).toBeHidden();
    await expect.poll(() => scrollY(page)).toBe(position);
    await expect(workspace).toBeFocused();
    await expect(workspace).toBeInViewport();

    await page.setViewportSize({ width: 767, height: 360 });
    await expect(menu).toHaveAttribute('aria-expanded', 'false');
    await expect(workspace).toBeFocused();
    expect(await scrollY(page)).toBe(position);
  });
}

test('UI-010: a pending logout survives reopening the drawer without a second activation', async ({ authedPage: page }) => {
  await page.setViewportSize({ width: 390, height: 420 });
  const { menu, sidebar, nav, logout } = navigation(page);
  let releaseLogout = () => {};
  const pendingLogout = new Promise<void>(resolve => { releaseLogout = resolve; });
  let requests = 0;
  await page.route('**/api/v1/auth/logout', async route => {
    requests += 1;
    await pendingLogout;
    await route.continue();
  });

  try {
    await menu.click();
    await logout.click();
    await expect.poll(() => requests).toBe(1);
    await expect(sidebar).toBeHidden();
    await expect(page.locator('html')).not.toHaveCSS('overflow-y', 'hidden');
    await expect.soft(menu).toBeFocused({ timeout: 2_000 });
    await menu.click();
    await expect(logout).toBeDisabled();
    const settings = nav.getByRole('button').last();
    await settings.focus();
    await page.keyboard.press('Tab');
    await expect(nav.getByRole('button').first()).toBeFocused();
    await page.keyboard.press('Shift+Tab');
    await expect(settings).toBeFocused();

    const bounds = (await logout.boundingBox())!;
    await page.mouse.click(bounds.x + bounds.width / 2, bounds.y + bounds.height / 2);
  } finally {
    releaseLogout();
  }
  await expect(page.getByRole('heading', { name: /登录 Deve Sub|Sign in to Deve Sub/ })).toBeVisible();
  expect(requests).toBe(1);
  await expect(page.locator('html')).not.toHaveCSS('overflow-y', 'hidden');
});

test('UI-010: dark drawer fits 320 px and 390 by 844, and reload starts closed', async ({ authedPage: page }, info) => {
  const { menu, sidebar, logout } = navigation(page);
  await page.evaluate(() => localStorage.setItem('theme', 'dark'));
  await page.reload();
  await expect(page.locator('html')).toHaveClass(/\bdark\b/);
  for (const { width, height } of [{ width: 320, height: 420 }, { width: 390, height: 844 }]) {
    await page.setViewportSize({ width, height });
    await menu.click();
    await expect(sidebar).toHaveCSS('width', '224px');
    await expect(sidebar).toHaveCSS('height', `${height}px`);
    await expectLogoutVisible(logout, height);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
    await page.screenshot({ path: info.outputPath(`dark-${width}x${height}.png`) });
    await page.reload();
    await expect(menu).toHaveAttribute('aria-expanded', 'false');
    await expect(sidebar).toBeHidden();
  }
});
