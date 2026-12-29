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
    });

    await page.locator('.theme-btn').click();
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    await page.screenshot({
      path: path.join(SHOTS_DIR, `landing-${vp.name}-dark.png`),
      fullPage: true,
    });
    await page.locator('.theme-btn').click();
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  }
});
