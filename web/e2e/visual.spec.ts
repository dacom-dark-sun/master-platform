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

async function assertA11yAndLayout(page: Page, label: string, width: number, checkKeyboard = false) {
  const report = await page.evaluate(() => {
    const lang = document.documentElement.lang;
    const overflowPx = document.documentElement.scrollWidth - window.innerWidth;
    const isVisible = (el: Element) => {
      const style = window.getComputedStyle(el);
      if (style.display === 'none' || style.visibility === 'hidden' || parseFloat(style.opacity) === 0) {
        return false;
      }
      const rect = el.getBoundingClientRect();
      return rect.width > 0 && rect.height > 0;
    };

    const hasMainLandmark = Array.from(document.querySelectorAll('main, [role="main"]')).some(isVisible);
    const visibleH1s = Array.from(document.querySelectorAll('h1')).filter(isVisible).length;
    const missingAlt = Array.from(document.querySelectorAll('img'))
      .filter(isVisible)
      .filter((img) => !img.hasAttribute('alt')).length;

    const getAriaLabelledByText = (el: Element) => {
      const ids = (el.getAttribute('aria-labelledby') || '').trim().split(/\s+/).filter(Boolean);
      return ids
        .map((id) => (document.getElementById(id)?.textContent || '').trim())
        .filter(Boolean)
        .join(' ');
    };

    const unnamedButtons = Array.from(document.querySelectorAll('button'))
      .filter(isVisible)
      .filter((btn) => {
        const text = (btn.textContent || '').trim();
        const aria = (btn.getAttribute('aria-label') || '').trim();
        const labelled = getAriaLabelledByText(btn);
        const title = (btn.getAttribute('title') || '').trim();
        const imgAlt = Array.from(btn.querySelectorAll('img[alt]'))
          .map((img) => (img.getAttribute('alt') || '').trim())
          .filter(Boolean)
          .join(' ');
        return !text && !aria && !labelled && !title && !imgAlt;
      }).length;

    const unlabeledControls = Array.from(document.querySelectorAll('input, select, textarea'))
      .filter(isVisible)
      .filter((ctrl) => {
        if (ctrl instanceof HTMLInputElement && ['hidden', 'submit', 'button'].includes(ctrl.type)) {
          return false;
        }
        const aria = (ctrl.getAttribute('aria-label') || '').trim();
        const labelled = getAriaLabelledByText(ctrl);
        if (aria || labelled) return false;
        if (ctrl.closest('label')) return false;
        const id = ctrl.getAttribute('id');
        if (id && document.querySelector(`label[for="${CSS.escape(id)}"]`)) return false;
        return true;
      })
      .map((ctrl) => `${ctrl.tagName.toLowerCase()}[name="${ctrl.getAttribute('name') || ''}"]`);

    // WCAG 2.1 AA 1.4.3: расчёт контрастности для видимых текстовых элементов с учётом композитинга альфа-фонов.
    const parseRgba = (raw: string): [number, number, number, number] | null => {
      const m = raw.match(/rgba?\(\s*([\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)(?:\s*,\s*([\d.]+))?\s*\)/);
      if (!m) return null;
      return [Number(m[1]), Number(m[2]), Number(m[3]), m[4] === undefined ? 1 : Number(m[4])];
    };
    const composite = (
      fg: [number, number, number, number],
      bg: [number, number, number]
    ): [number, number, number] => {
      const a = fg[3];
      return [
        fg[0] * a + bg[0] * (1 - a),
        fg[1] * a + bg[1] * (1 - a),
        fg[2] * a + bg[2] * (1 - a),
      ];
    };
    const luminance = ([r, g, b]: [number, number, number]) => {
      const toLin = (c: number) => {
        const s = c / 255;
        return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
      };
      return 0.2126 * toLin(r) + 0.7152 * toLin(g) + 0.0722 * toLin(b);
    };
    const contrastRatio = (c1: [number, number, number], c2: [number, number, number]) => {
      const l1 = luminance(c1);
      const l2 = luminance(c2);
      return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
    };
    const isDark = document.documentElement.getAttribute('data-theme') === 'dark';
    const rootBg: [number, number, number] = isDark ? [8, 11, 16] : [246, 248, 250];
    const effectiveBg = (el: Element): [number, number, number] => {
      const layers: [number, number, number, number][] = [];
      let cur: Element | null = el;
      while (cur) {
        const rgba = parseRgba(window.getComputedStyle(cur).backgroundColor);
        if (rgba && rgba[3] > 0) {
          layers.push(rgba);
          if (rgba[3] >= 0.999) break;
        }
        cur = cur.parentElement;
      }
      let out = rootBg;
      for (let i = layers.length - 1; i >= 0; i--) {
        out = composite(layers[i], out);
      }
      return out;
    };

    const lowContrast: string[] = [];
    for (const el of Array.from(document.querySelectorAll('body *'))) {
      if (!isVisible(el)) continue;
      if (el.closest('[aria-hidden="true"], .sr-only')) continue;
      if ((el as HTMLButtonElement).disabled || el.getAttribute('aria-disabled') === 'true') continue;
      const directText = Array.from(el.childNodes)
        .filter((n) => n.nodeType === Node.TEXT_NODE)
        .map((n) => (n.textContent || '').trim())
        .join(' ')
        .trim();
      if (!directText) continue;
      const style = window.getComputedStyle(el);
      if (parseFloat(style.opacity) < 0.95) continue;
      const fgRgba = parseRgba(style.color);
      if (!fgRgba) continue;
      const bg = effectiveBg(el);
      const fg = composite(fgRgba, bg);
      const ratio = contrastRatio(fg, bg);
      const fontSize = parseFloat(style.fontSize) || 14;
      const fontWeight = parseInt(style.fontWeight, 10) || 400;
      const isLarge = fontSize >= 24 || (fontSize >= 18.66 && fontWeight >= 700);
      const minRatio = isLarge ? 3.0 : 4.5;
      if (ratio + 0.05 < minRatio) {
        lowContrast.push(
          `${el.tagName.toLowerCase()}.${String(el.className || '').slice(0, 24)} "${directText.slice(0, 28)}" ratio=${ratio.toFixed(2)} (min ${minRatio})`
        );
      }
    }

    const bodyText = (document.body.innerText || '').toLowerCase();
    const forbiddenHits = ['кэшбэк', 'атрибуци', '30 дней'].filter((w) => bodyText.includes(w));
    return {
      lang,
      overflowPx,
      hasMainLandmark,
      visibleH1s,
      missingAlt,
      unnamedButtons,
      unlabeledControls,
      lowContrast,
      forbiddenHits,
    };
  });

  expect(report.lang, `${label} (${width}px): html[lang]`).toBe('ru');
  expect(report.hasMainLandmark, `${label} (${width}px): <main> landmark`).toBe(true);
  expect(report.overflowPx, `${label} (${width}px): horizontal overflow`).toBeLessThanOrEqual(1);
  expect(report.visibleH1s, `${label} (${width}px): single visible h1`).toBe(1);
  expect(report.missingAlt, `${label} (${width}px): img alt`).toBe(0);
  expect(report.unnamedButtons, `${label} (${width}px): button accessible name`).toBe(0);
  expect(report.unlabeledControls, `${label} (${width}px): form control labels`).toEqual([]);
  expect(report.lowContrast, `${label} (${width}px): WCAG 1.4.3 AA contrast`).toEqual([]);
  expect(report.forbiddenHits, `${label} (${width}px): forbidden terms`).toEqual([]);

  // WCAG 2.1.1 / 2.4.7: клавиатурный переход Tab и видимый индикатор focus-visible.
  if (checkKeyboard) {
    await page.keyboard.press('Tab');
    const focusInfo = await page.evaluate(() => {
      const active = document.activeElement as HTMLElement | null;
      if (!active || active === document.body || active === document.documentElement) {
        return { focused: false, hasFocusIndicator: false };
      }
      const style = window.getComputedStyle(active);
      const outlineVisible = style.outlineStyle !== 'none' && parseFloat(style.outlineWidth) >= 1;
      const shadowVisible = style.boxShadow !== 'none';
      active.blur();
      return { focused: true, hasFocusIndicator: outlineVisible || shadowVisible };
    });
    expect(focusInfo.focused, `${label} (${width}px): keyboard Tab focusable`).toBe(true);
    expect(focusInfo.hasFocusIndicator, `${label} (${width}px): visible focus-visible ring`).toBe(
      true
    );
  }
}

async function measureMobileLcpMs(page: Page, targetPath: string): Promise<number> {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript(() => {
    (window as unknown as { __mpLcp?: number }).__mpLcp = 0;
    const obs = new PerformanceObserver((list) => {
      const entries = list.getEntries();
      const last = entries[entries.length - 1];
      if (last) {
        (window as unknown as { __mpLcp?: number }).__mpLcp = last.startTime;
      }
    });
    obs.observe({ type: 'largest-contentful-paint', buffered: true });
  });
  await page.goto(targetPath, { waitUntil: 'networkidle' });
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  // Два кадра анимации после отрисовки контента гарантируют фиксацию LCP PerformanceObserver.
  await page.evaluate(
    () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve()))
      )
  );
  const lcpMs = await page.evaluate(() => {
    return (window as unknown as { __mpLcp?: number }).__mpLcp || 0;
  });
  expect(lcpMs, `E09 NFR2: real largest-contentful-paint entry on ${targetPath}`).toBeGreaterThan(0);
  return Math.round(lcpMs);
}

async function captureLightDark(page: Page, prefix: string, width: number, height: number) {
  await page.setViewportSize({ width, height });
  await page.evaluate(() => {
    window.scrollTo(0, 0);
    return document.fonts.ready;
  });
  // Для fullPage-съёмки мобильных экранов переводим фиксированный док в поток внизу страницы,
  // чтобы он не перекрывал карточки на середине длинного полотна.
  if (width < 960) {
    await page.addStyleTag({
      content: '.mobile-dock { position: static !important; margin: 0 12px 12px !important; } .workspace { padding-bottom: 24px !important; }',
    });
  }
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  await assertA11yAndLayout(page, `${prefix}-light`, width, width === 1280);
  await page.screenshot({
    path: path.join(SHOTS_DIR, `${prefix}-${width === 390 ? 'mobile-390' : 'desktop-1280'}-light.png`),
    fullPage: true,
    animations: 'disabled',
  });

  await toggleThemeForViewport(page, width);
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await assertA11yAndLayout(page, `${prefix}-dark`, width, false);
  await page.screenshot({
    path: path.join(SHOTS_DIR, `${prefix}-${width === 390 ? 'mobile-390' : 'desktop-1280'}-dark.png`),
    fullPage: true,
    animations: 'disabled',
  });

  await toggleThemeForViewport(page, width);
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
}

test('E01 root login page health, OG meta, mobile LCP and light/dark screenshots (390px + 1280px)', async ({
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

  const rootLcp = await measureMobileLcpMs(page, '/');
  expect(rootLcp, 'E09 NFR2 mobile LCP on /').toBeLessThanOrEqual(2000);
  await expect(page.getByRole('heading', { level: 1 })).toContainText('Вход');
  await captureLightDark(page, 'login', 390, 844);
  await captureLightDark(page, 'login', 1280, 860);
});

test('E02-E03 OTP login, 152-FZ consent, master showcase, media upload, settings and anonymous /@slug storefront', async ({
  page,
  browser,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/login', { waitUntil: 'networkidle' });
  await expect(page).toHaveURL(/\/$/);
  await expect(page.getByRole('heading', { level: 1 })).toContainText('Вход');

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

  // E09 NFR2: замер мобильного LCP публичной витрины /@slug (<= 2000 мс)
  const storefrontPerfPage = await anonContext.newPage();
  const storefrontLcp = await measureMobileLcpMs(storefrontPerfPage, `/@${slug}`);
  expect(storefrontLcp, 'E09 NFR2 mobile LCP on /@slug').toBeLessThanOrEqual(2000);
  await storefrontPerfPage.close();
  await anonContext.close();

  // Обновляем экран QR мастера — видим счётчик переходов = 1 и снимаем скриншоты QR
  await page.reload({ waitUntil: 'networkidle' });
  await expect(page.locator('.pass-stats .stat-num').first()).toHaveText('1');
  await captureLightDark(page, 'qr', 390, 844);
  await captureLightDark(page, 'qr', 1280, 860);

  // E05: Мастер включает копеечную подсказку и реквизиты СБП в профиле
  await page.evaluate(async (s) => {
    const res = await fetch('/api/v1/master/profile', {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        slug: s,
        display_name: 'Мастерская Анны Соколовой',
        specialty: 'Авторская керамика и мастер-классы',
        bio: 'Ручная лепка и гончарный круг',
        city: 'Москва',
        is_indexed: true,
        is_published: true,
        payment_sbp_phone: '+7 999 450-12-34',
        payment_note: 'Т-Банк / Сбербанк, Анна С.',
        kopek_hint_enabled: true,
        pickup_enabled: true,
        pickup_address: 'Москва, ул. Покровка, 14, стр. 2',
        pickup_schedule: 'Вт–Сб 12:00–20:00',
        pickup_contact: '+7 999 450-12-34',
        delivery_cdek_enabled: true,
        delivery_post_enabled: true,
        bonus_enabled: true,
        bonus_welcome_points: 200,
        bonus_percent: 5,
        bonus_max_redeem_percent: 30,
        require_client_email: false,
      }),
    });
    if (!res.ok) throw new Error(`Master update failed: ${res.status}`);
  }, slug);

  // Открываем экран заказов мастера (SSE подключён; используем domcontentloaded вместо networkidle для streaming-запроса)
  await page.goto('/app/master/orders', { waitUntil: 'domcontentloaded' });
  await expect(page.getByRole('heading', { level: 1, name: 'Заказы' })).toBeVisible();

  // Во втором контексте клиент входит по sandbox-login, открывает витрину /@slug по QR и оформляет заказ СДЭК
  const clientContext = await browser.newContext();
  const clientPage = await clientContext.newPage();
  await clientPage.setViewportSize({ width: 390, height: 844 });
  await clientPage.goto(`/q/${qrSlug}`, { waitUntil: 'networkidle' });
  await clientPage.evaluate(async (s) => {
    const res = await fetch('/api/v1/auth/sandbox-login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        email: `client-e2e-${s}@example.ru`,
        display_name: 'Иван Петров',
      }),
    });
    if (!res.ok) throw new Error(`Client sandbox login failed: ${res.status}`);
  }, suffix);

  await clientPage.reload({ waitUntil: 'networkidle' });
  await clientPage.getByText('Чайный сервиз на 4 персоны по эскизу').click();
  await clientPage.getByTestId('order-mode-shipping').click();
  await clientPage.getByTestId('order-address-input').fill('Москва, ПВЗ СДЭК ул. Мясницкая, 24');
  await clientPage.getByTestId('order-comment-input').fill('Матовая нефритовая глазурь');
  await clientPage.getByTestId('order-submit-btn').click();

  await expect(clientPage).toHaveURL(/\/app\/client\/orders$/);
  await expect(clientPage.getByText('Чайный сервиз на 4 персоны по эскизу')).toBeVisible();
  await clientPage.getByTestId('client-mark-paid-btn').click();
  await expect(clientPage.getByText('Ожидает подтверждения мастера')).toBeVisible();

  // Мастер получает новый заказ и отметку «Я оплатил» через SSE без ручной перезагрузки
  await expect(page.getByText('Чайный сервиз на 4 персоны по эскизу')).toBeVisible({ timeout: 10000 });
  await expect(page.getByText('Клиент отметил оплату')).toBeVisible({ timeout: 10000 });

  // Снимаем скриншоты заказов мастера (в статусе ожидания подтверждения оплаты)
  await captureLightDark(page, 'master-orders', 390, 844);
  await captureLightDark(page, 'master-orders', 1280, 860);

  // Мастер подтверждает предоплату, переводит в работу и оповещает с трек-номером СДЭК
  await page.getByTestId('confirm-payment-btn').click();
  await expect(page.getByText('Предоплата получена')).toBeVisible();
  await page.getByTestId('start-work-btn').click();
  await expect(page.getByText('В работе').first()).toBeVisible();
  await page.getByTestId('handover-btn').click();
  await page.getByTestId('handover-tracking-input').fill('CDEK-149283746');
  await page.getByTestId('handover-note-input').fill('Отправлено в пункт СДЭК на Покровке');
  await page.getByTestId('handover-submit-btn').click();
  await expect(page.getByText('CDEK-149283746')).toBeVisible();

  // Клиент получает статус «Готов к передаче» и трек-номер через SSE без перезагрузки!
  await expect(clientPage.getByText('CDEK-149283746')).toBeVisible({ timeout: 10000 });
  await captureLightDark(clientPage, 'client-orders', 390, 844);
  await captureLightDark(clientPage, 'client-orders', 1280, 860);

  // E06: Клиент открывает «Мои мастера» — видит Мастерскую Анны с приветственными баллами и меткой QR
  await clientPage.goto('/app/client/masters', { waitUntil: 'domcontentloaded' });
  await expect(clientPage.getByText('Мастерская Анны Соколовой')).toBeVisible();
  await expect(clientPage.getByText('Ярмарка 18 мая, стенд Б-4')).toBeVisible();
  await captureLightDark(clientPage, 'client-masters', 390, 844);
  await captureLightDark(clientPage, 'client-masters', 1280, 860);

  // E07: Клиент подтверждает согласие на анонсы мастеров, мастер публикует анонс с сегментом QR,
  // клиент видит анонс в /app/client/announcements и может отписаться в один клик
  await clientPage.evaluate(async () => {
    const res = await fetch('/api/v1/auth/consents', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ consent_type: 'marketing_announcements', granted: true }),
    });
    if (!res.ok) throw new Error(`Grant marketing consent failed: ${res.status}`);
  });

  // E06: Мастер открывает CRM «Клиенты», добавляет второго клиента вручную и проверяет скриншоты + экспорт CSV/XLSX
  await page.goto('/app/master/clients', { waitUntil: 'domcontentloaded' });
  await expect(page.getByText('Иван Петров')).toBeVisible();
  await page.getByTestId('add-client-btn').click();
  await page.getByTestId('client-name-input').fill('Мария Ковалёва');
  await page.getByTestId('client-phone-input').fill('+7 916 555-44-33');
  await page.getByTestId('client-notes-input').fill('Интересуется чайным сервизом в тёмной глазури');
  await page.getByTestId('client-save-btn').click();
  await expect(page.getByText('Мария Ковалёва')).toBeVisible();
  await captureLightDark(page, 'master-clients', 390, 844);
  await captureLightDark(page, 'master-clients', 1280, 860);

  // E07 + E10: Мастер открывает «Анонсы» (проверяем центрированное пустое состояние),
  // затем открывает подключение Telegram Stories (проверяем пошаговую инструкцию),
  // подключает Telegram-канал и Instagram, генерирует карточку-подложку на Canvas и публикует пост.
  await page.goto('/app/master/announcements', { waitUntil: 'domcontentloaded' });
  await expect(page.getByText('Недельный лимит защиты от спама')).toHaveCount(0);
  await expect(page.getByText('Лента публикаций пока пуста')).toBeVisible();
  await captureLightDark(page, 'master-announcements-empty', 390, 844);
  await captureLightDark(page, 'master-announcements-empty', 1280, 860);

  await page.getByTestId('tab-social-channels').click();
  await page.getByTestId('open-connect-social-btn').click();
  await page.getByTestId('connect-platform-select').selectOption('telegram_stories');
  await expect(page.getByTestId('connect-setup-guide')).toBeVisible();
  await expect(page.getByText('Пошаговая инструкция: Telegram Stories')).toBeVisible();
  for (const [w, h, label] of [
    [390, 844, 'mobile-390'],
    [1280, 860, 'desktop-1280'],
  ] as const) {
    await page.setViewportSize({ width: w, height: h });
    await page.evaluate(async () => {
      document.documentElement.setAttribute('data-theme', 'light');
      await document.fonts.ready;
      await Promise.allSettled(document.getAnimations().map((a) => a.finished));
    });
    await assertA11yAndLayout(page, `master-connect-guide-${label}-light`, w, false);
    await page.screenshot({
      path: path.join(SHOTS_DIR, `master-connect-guide-${label}-light.png`),
      animations: 'disabled',
    });
    await page.evaluate(async () => {
      document.documentElement.setAttribute('data-theme', 'dark');
      await Promise.allSettled(document.getAnimations().map((a) => a.finished));
    });
    await assertA11yAndLayout(page, `master-connect-guide-${label}-dark`, w, false);
    await page.screenshot({
      path: path.join(SHOTS_DIR, `master-connect-guide-${label}-dark.png`),
      animations: 'disabled',
    });
    await page.evaluate(() => {
      document.documentElement.setAttribute('data-theme', 'light');
    });
  }

  await page.getByTestId('connect-platform-select').selectOption('telegram_channel');
  await page.getByTestId('connect-display-name-input').fill('Керамика Анны (TG)');
  await page.getByTestId('connect-external-id-input').fill('@anna_ceramics');
  await page.getByTestId('connect-social-submit-btn').click();
  await expect(page.getByText('Керамика Анны (TG)')).toBeVisible();

  await page.getByTestId('open-connect-social-btn').click();
  await page.getByTestId('connect-platform-select').selectOption('instagram');
  await page.getByTestId('connect-display-name-input').fill('anna.ceramics');
  await page.getByTestId('connect-external-id-input').fill('17841400123456789');
  await page.getByTestId('connect-access-token-input').fill('IGQWRP_e2e_test_token_123456');
  await page.getByTestId('connect-social-submit-btn').click();
  await expect(page.getByText('anna.ceramics')).toBeVisible();

  await captureLightDark(page, 'master-social-channels', 390, 844);
  await captureLightDark(page, 'master-social-channels', 1280, 860);

  await page.getByTestId('tab-social-plan').click();
  await page.getByTestId('create-announcement-btn').click();
  await page.getByTestId('announcement-title-input').fill('Свежий обжиг: кружки и чайники');
  await page
    .getByTestId('announcement-body-input')
    .fill('В субботу с 12:00 достаём из печи новую серию кружек в нефритовой глазури.');
  await page.getByTestId('generate-story-card-btn').click();
  await expect(page.locator('.composer-preview-item')).toBeVisible();
  await page.getByTestId('ig-kind-story').click();
  await page.getByTestId('announcement-submit-btn').click();
  await expect(page.getByText('Свежий обжиг: кружки и чайники').first()).toBeVisible();
  await expect(page.getByTestId('social-post-media-stage').first()).toBeVisible();
  await captureLightDark(page, 'master-announcements', 390, 844);
  await captureLightDark(page, 'master-announcements', 1280, 860);

  // Проверяем раскрытие деталей по клику на компактную иконку соцсети (Postiz-стиль)
  await page.getByTestId('channel-icon-btn').nth(1).click();
  await expect(page.getByTestId('channel-detail-panel')).toBeVisible();

  // E07: Клиент открывает /app/client/announcements — видит анонс мастера, снимает скриншоты и отправляет жалобу оператору (E08)
  await clientPage.goto('/app/client/announcements', { waitUntil: 'domcontentloaded' });
  await expect(clientPage.getByText('Свежий обжиг: кружки и чайники')).toBeVisible({
    timeout: 10000,
  });
  await captureLightDark(clientPage, 'client-announcements', 390, 844);
  await captureLightDark(clientPage, 'client-announcements', 1280, 860);

  // E08: Клиент отправляет жалобу на анонс оператору платформы
  await clientPage.getByTestId('client-report-btn').first().click();
  await clientPage
    .getByTestId('report-details-input')
    .fill('Проверка работы формы жалобы оператору платформы.');
  await clientPage.getByTestId('report-submit-btn').click();
  await expect(clientPage.getByText('Жалоба отправлена оператору платформы')).toBeVisible();
  await clientContext.close();

  // E08/E09: Переходим в профиль, проверяем каналы уведомлений, реальный экспорт CSV/XLSX и API-токен для ИИ-агента
  await page.goto('/app/profile', { waitUntil: 'domcontentloaded' });
  await expect(page.getByTestId('notification-channels-card')).toBeVisible();
  await expect(page.getByTestId('export-csv-link')).toBeVisible();
  await expect(page.getByTestId('export-xlsx-link')).toBeVisible();

  const csvRes = await page.request.get('/api/v1/master/clients/export?format=csv');
  expect(csvRes.status()).toBe(200);
  expect(csvRes.headers()['content-type']).toContain('text/csv');
  const csvBody = (await csvRes.body()).toString('utf8');
  expect(csvBody.startsWith('\uFEFF')).toBe(true);
  expect(csvBody).toContain('Иван Петров');
  expect(csvBody).toContain('Мария Ковалёва');

  const xlsxRes = await page.request.get('/api/v1/master/clients/export?format=xlsx');
  expect(xlsxRes.status()).toBe(200);
  expect(xlsxRes.headers()['content-type']).toContain(
    'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'
  );
  const xlsxBuf = await xlsxRes.body();
  expect(xlsxBuf.subarray(0, 2).toString('ascii')).toBe('PK');

  await expect(page.getByTestId('api-tokens-card')).toBeVisible();
  await page.getByTestId('create-api-token-btn').click();
  await page.getByTestId('api-token-name-input').fill('ИИ-помощник мастерской');
  await page.getByTestId('api-token-submit-btn').click();
  await expect(page.getByTestId('new-api-token-reveal')).toBeVisible();
  await captureLightDark(page, 'profile', 390, 844);
  await captureLightDark(page, 'profile', 1280, 860);
  await page.getByRole('button', { name: 'Выйти из аккаунта' }).click();
  await expect(page).toHaveURL(/\/$/);

  // E09 152-ФЗ: самостоятельное удаление ПДн нового пользователя (<= 60 сек + отзыв сессии)
  const delContext = await browser.newContext();
  const delPage = await delContext.newPage();
  await delPage.goto('/', { waitUntil: 'networkidle' });
  await delPage.evaluate(async (s) => {
    const res = await fetch('/api/v1/auth/sandbox-login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        email: `del-e2e-${s}@example.ru`,
        display_name: 'Тест Удаления ПДн',
      }),
    });
    if (!res.ok) throw new Error(`Delete-test login failed: ${res.status}`);
  }, suffix);
  const startedAt = Date.now();
  const delRes = await delPage.request.post('/api/v1/auth/delete-account');
  expect(delRes.status()).toBe(200);
  expect(Date.now() - startedAt).toBeLessThanOrEqual(60_000);
  const meAfterDel = await delPage.request.get('/api/v1/auth/me');
  expect(meAfterDel.status()).toBe(401);
  await delContext.close();

  // E08: Оператор платформы входит в /admin, проверяет очередь jobs, жалобу и журнал аудита + скриншоты
  const opContext = await browser.newContext();
  const opPage = await opContext.newPage();
  await opPage.goto('/', { waitUntil: 'networkidle' });
  await opPage.evaluate(async (s) => {
    const res = await fetch('/api/v1/auth/sandbox-login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        email: `op-e2e-${s}@example.ru`,
        display_name: 'Оператор Платформы',
        role: 'operator',
      }),
    });
    if (!res.ok) throw new Error(`Operator sandbox login failed: ${res.status}`);
  }, suffix);
  await opPage.goto('/admin', { waitUntil: 'domcontentloaded' });
  await expect(opPage.getByTestId('operator-reports-card')).toBeVisible();
  await expect(
    opPage.getByText('Проверка работы формы жалобы оператору платформы.')
  ).toBeVisible();
  await expect(opPage.getByTestId('operator-audit-card')).toBeVisible();
  await captureLightDark(opPage, 'operator-panel', 390, 844);
  await captureLightDark(opPage, 'operator-panel', 1280, 860);
  await opContext.close();
});
