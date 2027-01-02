// Клиентский генератор чередующихся текстовых карточек-подложек (0% нагрузки на CPU сервера).
// 1080x1350 (Пост 4:5) и 1080x1920 (История 9:16), авто-подбор кегля с точным замером заголовка
// и основного текста, авто-нарезка на слайды «1/2», «2/2» и чередование тем.

export type CardTheme = 'light' | 'dark' | 'jade';
export type CardFormat = 'story' | 'post';

export interface GeneratedSlide {
  blob: Blob;
  width: number;
  height: number;
  theme: CardTheme;
  index: number;
  total: number;
}

interface StyledLine {
  text: string;
  isHeadline: boolean;
  isSpacer?: boolean;
}

const PALETTE: Record<
  CardTheme,
  { bg: string; ink: string; muted: string; accent: string; line: string }
> = {
  light: {
    bg: '#F6F8FA',
    ink: '#0B111A',
    muted: '#4B5565',
    accent: '#047857',
    line: 'rgba(11, 17, 26, 0.12)',
  },
  dark: {
    bg: '#0B111A',
    ink: '#F1F5F9',
    muted: '#94A3B8',
    accent: '#10B981',
    line: 'rgba(241, 245, 249, 0.16)',
  },
  jade: {
    bg: '#064E3B',
    ink: '#F8FAFC',
    muted: '#A7F3D0',
    accent: '#6EE7B7',
    line: 'rgba(167, 243, 208, 0.22)',
  },
};

function wrapParagraph(
  ctx: CanvasRenderingContext2D,
  text: string,
  maxWidth: number
): string[] {
  const words = text.split(/\s+/).filter(Boolean);
  if (words.length === 0) return [];
  const lines: string[] = [];
  let current = words[0];
  for (let i = 1; i < words.length; i++) {
    const candidate = `${current} ${words[i]}`;
    if (ctx.measureText(candidate).width <= maxWidth) {
      current = candidate;
    } else {
      lines.push(current);
      current = words[i];
    }
  }
  lines.push(current);
  return lines;
}

function paginateStyledLines(
  ctx: CanvasRenderingContext2D,
  title: string,
  body: string,
  headFont: string,
  bodyFont: string,
  maxWidth: number,
  maxLinesPerSlide: number
): StyledLine[][] {
  const allLines: StyledLine[] = [];

  const cleanTitle = title.trim();
  if (cleanTitle) {
    ctx.font = headFont;
    for (const line of wrapParagraph(ctx, cleanTitle, maxWidth)) {
      allLines.push({ text: line, isHeadline: true });
    }
    if (body.trim()) {
      allLines.push({ text: '', isHeadline: false, isSpacer: true });
    }
  }

  const cleanBody = body.replace(/\r\n/g, '\n').trim();
  if (cleanBody) {
    ctx.font = bodyFont;
    const paragraphs = cleanBody.split('\n').map((p) => p.trim());
    for (let i = 0; i < paragraphs.length; i++) {
      if (!paragraphs[i]) {
        if (allLines.length > 0 && !allLines[allLines.length - 1].isSpacer) {
          allLines.push({ text: '', isHeadline: false, isSpacer: true });
        }
        continue;
      }
      for (const line of wrapParagraph(ctx, paragraphs[i], maxWidth)) {
        allLines.push({ text: line, isHeadline: false });
      }
      if (i < paragraphs.length - 1) {
        allLines.push({ text: '', isHeadline: false, isSpacer: true });
      }
    }
  }

  while (allLines.length > 0 && allLines[allLines.length - 1].isSpacer) {
    allLines.pop();
  }
  if (allLines.length === 0) return [[{ text: '', isHeadline: false }]];

  const slides: StyledLine[][] = [];
  let cur: StyledLine[] = [];
  for (const line of allLines) {
    if (cur.length >= maxLinesPerSlide && !line.isSpacer) {
      slides.push(cur);
      cur = [line];
    } else if (cur.length === 0 && line.isSpacer) {
      continue;
    } else {
      cur.push(line);
    }
  }
  if (cur.length > 0) {
    slides.push(cur);
  }
  return slides;
}

export async function renderTextCardSlides(opts: {
  title: string;
  body: string;
  headerLabel: string;
  footerSlug?: string;
  theme: CardTheme;
  alternateThemes?: boolean;
  format: CardFormat;
}): Promise<GeneratedSlide[]> {
  const width = 1080;
  const height = opts.format === 'story' ? 1920 : 1350;
  const safeTop = opts.format === 'story' ? 270 : 110;
  const safeBottom = opts.format === 'story' ? 260 : 110;
  const padX = 96;
  const contentWidth = width - padX * 2;
  const usableHeight = height - safeTop - safeBottom - 160;

  const measureCanvas = document.createElement('canvas');
  measureCanvas.width = width;
  measureCanvas.height = height;
  const mctx = measureCanvas.getContext('2d');
  if (!mctx) {
    throw new Error('Браузер не поддерживает Canvas 2D для генерации карточек');
  }

  // Подбираем комфортный кегль (от 54px до 40px) с раздельным замером заголовка и основного текста.
  let chosenFontSize = 44;
  let pages: StyledLine[][] = [];
  for (const fs of [54, 48, 44, 40]) {
    const headFont = `700 ${Math.round(fs * 1.15)}px Geologica, Onest, sans-serif`;
    const bodyFont = `500 ${fs}px Onest, -apple-system, BlinkMacSystemFont, sans-serif`;
    const lineHeight = Math.round(fs * 1.46);
    const maxLines = Math.max(4, Math.floor(usableHeight / lineHeight));
    const candidate = paginateStyledLines(
      mctx,
      opts.title,
      opts.body,
      headFont,
      bodyFont,
      contentWidth,
      maxLines
    );
    chosenFontSize = fs;
    pages = candidate;
    if (candidate.length === 1) break;
  }

  const headFont = `700 ${Math.round(chosenFontSize * 1.15)}px Geologica, Onest, sans-serif`;
  const bodyFont = `500 ${chosenFontSize}px Onest, -apple-system, BlinkMacSystemFont, sans-serif`;

  const themeOrder: CardTheme[] =
    opts.theme === 'dark'
      ? ['dark', 'light']
      : opts.theme === 'jade'
        ? ['jade', 'light']
        : ['light', 'dark'];

  const slides: GeneratedSlide[] = [];
  for (let idx = 0; idx < pages.length; idx++) {
    const slideTheme = opts.alternateThemes ? themeOrder[idx % themeOrder.length] : opts.theme;
    const pal = PALETTE[slideTheme];
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext('2d');
    if (!ctx) continue;

    // Фон
    ctx.fillStyle = pal.bg;
    ctx.fillRect(0, 0, width, height);

    // Акцентная полоска сверху безопасной зоны
    ctx.fillStyle = pal.accent;
    ctx.fillRect(padX, safeTop, 64, 6);

    // Шапка — название мастерской
    ctx.fillStyle = pal.muted;
    ctx.font = '600 28px Geologica, Onest, sans-serif';
    ctx.fillText(opts.headerLabel.toUpperCase().slice(0, 42), padX, safeTop + 56, contentWidth);

    // Тонкая разделительная линия
    ctx.fillStyle = pal.line;
    ctx.fillRect(padX, safeTop + 82, contentWidth, 2);

    // Заголовок и основной текст
    const lines = pages[idx];
    const lineHeight = Math.round(chosenFontSize * 1.46);
    const headLineHeight = Math.round(chosenFontSize * 1.56);
    const footerY = height - safeBottom + 10;
    const baseStartY = safeTop + 156;
    const blockHeight = lines.reduce(
      (acc, l) =>
        acc +
        (l.isSpacer || !l.text
          ? Math.round(lineHeight * 0.55)
          : l.isHeadline
            ? headLineHeight
            : lineHeight),
      0
    );
    const availableBodyHeight = Math.max(0, footerY - 88 - baseStartY);
    const centerOffset =
      pages.length === 1 && blockHeight < availableBodyHeight
        ? Math.round((availableBodyHeight - blockHeight) * 0.38)
        : 0;
    let y = baseStartY + centerOffset;
    for (const line of lines) {
      if (line.isSpacer || !line.text) {
        y += Math.round(lineHeight * 0.55);
        continue;
      }
      ctx.fillStyle = pal.ink;
      ctx.font = line.isHeadline ? headFont : bodyFont;
      ctx.fillText(line.text, padX, y, contentWidth);
      y += line.isHeadline ? headLineHeight : lineHeight;
    }

    // Подвал: ссылка на витрину и счётчик слайдов «1/2»
    ctx.fillStyle = pal.line;
    ctx.fillRect(padX, footerY - 46, contentWidth, 2);
    if (opts.footerSlug) {
      ctx.fillStyle = pal.accent;
      ctx.font = '600 30px Onest, sans-serif';
      ctx.fillText(`/@${opts.footerSlug}`, padX, footerY);
    }
    if (pages.length > 1) {
      const counter = `${idx + 1} / ${pages.length}`;
      ctx.fillStyle = pal.muted;
      ctx.font = '600 28px Onest, sans-serif';
      const tw = ctx.measureText(counter).width;
      ctx.fillText(counter, width - padX - tw, footerY);
    }

    const blob = await new Promise<Blob>((resolve, reject) => {
      canvas.toBlob(
        (b) => (b ? resolve(b) : reject(new Error('Не удалось сформировать изображение карточки'))),
        'image/jpeg',
        0.88
      );
    });
    slides.push({
      blob,
      width,
      height,
      theme: slideTheme,
      index: idx + 1,
      total: pages.length,
    });
  }

  return slides;
}
