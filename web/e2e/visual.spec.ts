import { expect, test, type Page } from '@playwright/test';
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';

const SHOTS_DIR = path.resolve('e2e-screenshots');

// Генерируем спокойный студийный PNG 240x300 (проверяет кадрирование 4:3 и WebP/JPEG сжатие <= 300 КБ).
function makeStudioPng(width: number, height: number): Buffer {
  const crcTable = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    crcTable[n] = c >>> 0;
  }
  const crc32 = (buf: Buffer) => {
    let c = 0xffffffff;
    for (let i = 0; i < buf.length; i++) c = crcTable[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (type: string, data: Buffer) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length, 0);
    const t = Buffer.from(type, 'ascii');
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(Buffer.concat([t, data])), 0);
    return Buffer.concat([len, t, data, crc]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 2; // RGB
  const raw = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++) {
    const row = y * (width * 3 + 1);
    raw[row] = 0;
    for (let x = 0; x < width; x++) {
      const idx = row + 1 + x * 3;
      // Мягкий студийный градиент от светло-серого фона к матовому графитово-нефритовому силуэту кружки.
      const dx = (x - width / 2) / (width * 0.34);
      const dy = (y - height * 0.56) / (height * 0.34);
      const inVessel = Math.abs(dx) < 0.72 && dy > -0.65 && dy < 0.75;
      if (inVessel) {
        const shade = Math.round(52 + (1 - Math.abs(dx)) * 34);
        raw[idx] = shade;
        raw[idx + 1] = shade + 34;
        raw[idx + 2] = shade + 28;
      } else {
        const bg = Math.round(234 - (y / height) * 18);
        raw[idx] = bg;
        raw[idx + 1] = bg + 4;
        raw[idx + 2] = bg + 8;
      }
    }
  }
  const idat = zlib.deflateSync(raw);
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', ihdr),
    chunk('IDAT', idat),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

test.beforeAll(() => {
  fs.mkdirSync(SHOTS_DIR, { recursive: true });
});

async function toggleThemeForViewport(page: Page, width: number) {
  if (width >= 960) {
    const railBtn = page.locator('.rail-theme-btn');
    if (await railBtn.isVisible()) {
      await railBtn.click();
      return;
    }
  }
  const mobileBtn = page.locator('.mobile-header button.icon-btn');
  if (await mobileBtn.isVisible()) {
    await mobileBtn.click();
    return;
  }
  await page.locator('.theme-btn').click();
}

async function captureLightDark(page: Page, prefix: string, width: number, height: number) {
  await page.setViewportSize({ width, height });
  await page.evaluate(() => document.fonts.ready);
  // Для fullPage-съёмки мобильных экранов переводим фиксированный док в поток внизу страницы,
  // чтобы он не перекрывал карточки на середине длинного полотна.
  if (width < 960) {
    await page.addStyleTag({
      content: '.mobile-dock { position: static !important; margin: 0 12px 12px !important; } .workspace { padding-bottom: 24px !important; }',
    });
  }
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  await page.screenshot({
    path: path.join(SHOTS_DIR, `${prefix}-${width === 390 ? 'mobile-390' : 'desktop-1280'}-light.png`),
    fullPage: true,
    animations: 'disabled',
  });

  await toggleThemeForViewport(page, width);
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.screenshot({
    path: path.join(SHOTS_DIR, `${prefix}-${width === 390 ? 'mobile-390' : 'desktop-1280'}-dark.png`),
    fullPage: true,
    animations: 'disabled',
  });

  await toggleThemeForViewport(page, width);
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
}

test('E01 landing page health, OG meta and light/dark screenshots (390px + 1280px)', async ({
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

  await page.goto('/', { waitUntil: 'networkidle' });
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  await captureLightDark(page, 'landing', 390, 844);
  await captureLightDark(page, 'landing', 1280, 860);
});

test('E02-E03 OTP login, 152-FZ consent, master showcase, media upload, settings and anonymous /@slug storefront', async ({
  page,
  browser,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/login', { waitUntil: 'networkidle' });
  await expect(page.getByRole('heading', { level: 1 })).toContainText('Вход');
  await captureLightDark(page, 'login', 390, 844);
  await captureLightDark(page, 'login', 1280, 860);

  await page.setViewportSize({ width: 390, height: 844 });
  const suffix = String(Date.now()).slice(-6);
  const testEmail = `e2e-${suffix}@master.ru`;
  const slug = `anna-e2e-${suffix}`;

  await page.locator('input[name="email"]').fill(testEmail);
  await page.getByRole('button', { name: 'Получить одноразовый код' }).click();

  const hint = page.getByTestId('sandbox-otp-hint');
  await expect(hint).toBeVisible();
  const code = (await hint.locator('strong').innerText()).trim();
  expect(code).toMatch(/^\d{6}$/);

  const pdnBox = page.getByTestId('consent-pdn');
  await expect(pdnBox).not.toBeChecked();
  await pdnBox.check();
  await page.getByTestId('consent-marketing').check();

  await page.locator('input.code-input').fill(code);
  await page.locator('input[autocomplete="name"]').fill('Анна Соколова');
  await page.getByRole('button', { name: 'Подтвердить и войти' }).click();

  // Вход переводит в кабинет мастера /app/master/showcase (3-минутный онбординг).
  await expect(page).toHaveURL(/\/app\/master\/showcase$/);
  await page.getByTestId('onboard-display-name').fill('Мастерская Анны Соколовой');
  await page.getByTestId('onboard-slug').fill(slug);
  await page.getByTestId('onboard-specialty').fill('Авторская керамика и мастер-классы');
  await page.getByTestId('onboard-city').fill('Москва');
  await page.getByTestId('onboard-submit').click();

  await expect(page.getByText(`/@${slug}`)).toBeVisible();

  // Добавляем 1-ю позицию через UI с реальной загрузкой фото (сжатие <= 300 КБ).
  await page.getByTestId('add-item-btn').click();
  await page.getByTestId('item-title-input').fill('Кружка из каменной массы, 320 мл');
  await page.getByTestId('item-price-input').fill('2800');
  await page.locator('textarea').fill('Ручная лепка, высокотемпературный обжиг 1220\u00A0°C, матовая глазурь.');
  await page.getByTestId('item-photo-upload').setInputFiles({
    name: 'mug.png',
    mimeType: 'image/png',
    buffer: makeStudioPng(240, 300),
  });
  await expect(page.locator('.photo-thumb img')).toBeVisible();
  await page.getByTestId('item-save-btn').click();
  await expect(page.getByText('Кружка из каменной массы, 320 мл')).toBeVisible();

  // Добавляем ещё 2 категории («На заказ» и «Обучение») через API текущей сессии для полной сетки.
  await page.evaluate(async () => {
    const items = [
      {
        category: 'custom',
        title: 'Чайный сервиз на 4 персоны по эскизу',
        description: 'Индивидуальный подбор глазури и фактуры глины, срок изготовления 14 дней.',
        price_kopeks: 1450000,
        prepay_mode: 'percent',
        prepay_value: 30,
        duration_label: 'Срок до 14 дней',
        photos: [],
        is_active: true,
        sort_order: 1,
      },
      {
        category: 'workshop',
        title: 'Мастер-класс на гончарном круге',
        description: 'Индивидуальное занятие в студии: 2 изделия с обжигом и покрытием глазурью.',
        price_kopeks: 420000,
        prepay_mode: 'fixed',
        prepay_value: 150000,
        duration_label: '2 часа · все материалы включены',
        photos: [],
        is_active: true,
        sort_order: 2,
      },
    ];
    for (const item of items) {
      const res = await fetch('/api/v1/master/catalog-items', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(item),
      });
      if (!res.ok) throw new Error(`Seed failed: ${res.status}`);
    }
  });

  await page.reload({ waitUntil: 'networkidle' });
  await expect(page.getByText('Мастер-класс на гончарном круге')).toBeVisible();

  // Скриншоты витрины в кабинете мастера (390px + 1280px, светлая/тёмная)
  await captureLightDark(page, 'showcase', 390, 844);
  await captureLightDark(page, 'showcase', 1280, 860);

  // Скриншоты единого экрана «Профиль и настройки» (390px + 1280px, светлая/тёмная)
  await page.goto('/app/profile', { waitUntil: 'networkidle' });
  await expect(page.getByText('Почта подтверждена')).toBeVisible();
  await captureLightDark(page, 'profile', 390, 844);
  await captureLightDark(page, 'profile', 1280, 860);

  // E04: Создаём 2 размеченных QR-кода, сканируем /q/<code> анонимно и проверяем метку + скриншоты
  await page.goto('/app/master/qr', { waitUntil: 'networkidle' });
  const qrSlug = `fair-${suffix}`;
  await page.getByTestId('create-qr-btn').click();
  await page.getByTestId('qr-label-input').fill('Ярмарка 18 мая, стенд Б-4');
  await page.getByTestId('qr-code-input').fill(qrSlug);
  await page.getByTestId('qr-bonus-input').fill('200');
  await page.getByTestId('qr-save-btn').click();
  await expect(page.getByText('Ярмарка 18 мая, стенд Б-4').first()).toBeVisible();

  await page.evaluate(async (s) => {
    await fetch('/api/v1/master/qr-codes', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        code: `pack-${s}`,
        label: 'Карточка в упаковку заказа',
        welcome_bonus_points: 100,
        is_pinned: false,
      }),
    });
  }, suffix);

  // Анонимное сканирование /q/{qrSlug} -> редирект на /@slug?qr_src={qrSlug} + бессрочная метка в localStorage
  const anonContext = await browser.newContext();
  const anonPage = await anonContext.newPage();
  const pubResp = await anonPage.goto(`/q/${qrSlug}`, { waitUntil: 'networkidle' });
  expect(pubResp?.status()).toBe(200);
  await expect(anonPage).toHaveURL(new RegExp(`/@${slug}\\?qr_src=${qrSlug}$`));
  const storedQr = await anonPage.evaluate(() => localStorage.getItem('mp_qr_src'));
  expect(storedQr).toBe(qrSlug);

  const rawHtml = await pubResp!.text();
  expect(rawHtml).toContain('Мастерская Анны Соколовой');
  expect(rawHtml).toContain('id="mp-initial-state"');
  expect(rawHtml).not.toContain('noindex, nofollow');

  await expect(anonPage.getByRole('heading', { level: 1 })).toContainText(
    'Мастерская Анны Соколовой'
  );
  await expect(anonPage.getByText('Кружка из каменной массы, 320 мл')).toBeVisible();
  await expect(anonPage.getByText('152-ФЗ')).toHaveCount(0);

  await captureLightDark(anonPage, 'storefront', 390, 844);
  await captureLightDark(anonPage, 'storefront', 1280, 860);
  await anonContext.close();

  // Обновляем экран QR мастера — видим счётчик переходов = 1 и снимаем скриншоты QR
  await page.reload({ waitUntil: 'networkidle' });
  await expect(page.locator('.pass-stats .stat-num').first()).toHaveText('1');
  await captureLightDark(page, 'qr', 390, 844);
  await captureLightDark(page, 'qr', 1280, 860);

  // Переходим в профиль и выходим из аккаунта
  await page.goto('/app/profile', { waitUntil: 'networkidle' });
  await page.getByRole('button', { name: 'Выйти из аккаунта' }).click();
  await expect(page).toHaveURL(/\/login$/);
});
