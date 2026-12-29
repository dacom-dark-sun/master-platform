import { expect, test } from '@playwright/test';
import fs from 'node:fs';
import path from 'node:path';

const SHOTS_DIR = path.resolve('e2e-screenshots');

test.beforeAll(() => {
  fs.mkdirSync(SHOTS_DIR, { recursive: true });
});

test('landing page health, OG meta and light/dark screenshots (390px + 1280px)', async ({
  page,
  request,
}) => {
  const health = await request.get('/healthz');
  expect(health.status()).toBe(200);
  const body = await health.json();
  expect(body.status).toBe('ok');

  const manifest = await request.get('/manifest.webmanifest');
  expect(manifest.status()).toBe(200);

  const missingApi = await request.get('/api/v1/nonexistent');
  expect(missingApi.status()).toBe(404);
  const missingBody = await missingApi.json();
  expect(missingBody.error.code).toBe('NOT_FOUND');

  for (const vp of [
    { name: 'mobile-390', width: 390, height: 844 },
    { name: 'desktop-1280', width: 1280, height: 860 },
  ]) {
    await page.setViewportSize({ width: vp.width, height: vp.height });
    await page.goto('/', { waitUntil: 'networkidle' });
    await page.evaluate(() => document.fonts.ready);
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    await page.screenshot({
      path: path.join(SHOTS_DIR, `landing-${vp.name}-light.png`),
      fullPage: true,
      animations: 'disabled',
    });

    await page.locator('.theme-btn').click();
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    await page.screenshot({
      path: path.join(SHOTS_DIR, `landing-${vp.name}-dark.png`),
      fullPage: true,
      animations: 'disabled',
    });
    await page.locator('.theme-btn').click();
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  }
});

test('E02 Email OTP login, explicit 152-FZ consent, account screen and logout (390px + 1280px)', async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/login', { waitUntil: 'networkidle' });
  await page.evaluate(() => document.fonts.ready);
  await expect(page.getByRole('heading', { level: 1 })).toContainText('Вход');
  await page.screenshot({
    path: path.join(SHOTS_DIR, 'login-mobile-390-light.png'),
    fullPage: true,
    animations: 'disabled',
  });

  await page.locator('.theme-btn').click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.screenshot({
    path: path.join(SHOTS_DIR, 'login-mobile-390-dark.png'),
    fullPage: true,
    animations: 'disabled',
  });
  await page.locator('.theme-btn').click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');

  await page.setViewportSize({ width: 1280, height: 860 });
  await page.screenshot({
    path: path.join(SHOTS_DIR, 'login-desktop-1280-light.png'),
    fullPage: true,
    animations: 'disabled',
  });
  await page.locator('.theme-btn').click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.screenshot({
    path: path.join(SHOTS_DIR, 'login-desktop-1280-dark.png'),
    fullPage: true,
    animations: 'disabled',
  });
  await page.locator('.theme-btn').click();

  await page.setViewportSize({ width: 390, height: 844 });
  const testEmail = `e2e-${Date.now()}@master.ru`;
  await page.locator('input[name="email"]').fill(testEmail);
  await page.getByRole('button', { name: 'Получить одноразовый код' }).click();

  const hint = page.getByTestId('sandbox-otp-hint');
  await expect(hint).toBeVisible();
  const code = (await hint.locator('strong').innerText()).trim();
  expect(code).toMatch(/^\d{6}$/);

  // По 152-ФЗ чекбоксы согласия по умолчанию сняты — проверяем это явно!
  const pdnBox = page.getByTestId('consent-pdn');
  await expect(pdnBox).not.toBeChecked();
  await pdnBox.check();
  await page.getByTestId('consent-marketing').check();

  await page.locator('input.code-input').fill(code);
  await page.locator('input[autocomplete="name"]').fill('Анна Керамика');
  await page.getByRole('button', { name: 'Подтвердить и войти' }).click();

  await expect(page).toHaveURL(/\/app$/);
  await expect(page.getByRole('heading', { level: 1 })).toContainText('Анна Керамика');
  await expect(page.getByText('Почта подтверждена')).toBeVisible();

  await page.screenshot({
    path: path.join(SHOTS_DIR, 'account-mobile-390-light.png'),
    fullPage: true,
    animations: 'disabled',
  });
  await page.locator('.theme-btn').click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.screenshot({
    path: path.join(SHOTS_DIR, 'account-mobile-390-dark.png'),
    fullPage: true,
    animations: 'disabled',
  });
  await page.locator('.theme-btn').click();

  await page.setViewportSize({ width: 1280, height: 860 });
  await page.screenshot({
    path: path.join(SHOTS_DIR, 'account-desktop-1280-light.png'),
    fullPage: true,
    animations: 'disabled',
  });
  await page.locator('.theme-btn').click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.screenshot({
    path: path.join(SHOTS_DIR, 'account-desktop-1280-dark.png'),
    fullPage: true,
    animations: 'disabled',
  });

  await page.getByRole('button', { name: 'Выйти' }).click();
  await expect(page).toHaveURL(/\/login$/);
});
