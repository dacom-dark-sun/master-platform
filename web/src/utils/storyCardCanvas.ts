// Клиентский генератор чередующихся текстовых карточек-подложек (0% нагрузки на CPU сервера).
// Аналог helpers/note_card.py на HTML5 Canvas: 1080x1920 (Истории) и 1080x1350 (Пост),
// авто-подбор кегля, авто-нарезка на слайды «1/2», «2/2» и чередование тем.

export type CardTheme = 'light' | 'dark' | 'jade';
export type CardFormat = 'story' | 'post';

export interface GeneratedSlide {
  blob: Blob;
  previewUrl: string;
  width: number;
  height: number;
  theme: CardTheme;
  index: number;
  total: number;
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

function paginateText(
  ctx: CanvasRenderingContext2D,
  rawText: string,
  maxWidth: number,
  maxLinesPerSlide: number
): string[][] {
  const paragraphs = rawText
    .replace(/\r\n/g, '\n')
    .split('\n')
    .map((p) => p.trim());
  const allLines: string[] = [];
  for (let i = 0; i < paragraphs.length; i++) {
    if (!paragraphs[i]) {
      if (allLines.length > 0 && allLines[allLines.length - 1] !== '') {
        allLines.push('');
      }
      continue;
    }
    const wrapped = wrapParagraph(ctx, paragraphs[i], maxWidth);
    allLines.push(...wrapped);
    if (i < paragraphs.length - 1) {
      allLines.push('');
    }
  }
  while (allLines.length > 0 && allLines[allLines.length - 1] === '') {
    allLines.pop();
  }
  if (allLines.length === 0) return [['']];

  const slides: string[][] = [];
  let cur: string[] = [];
  for (const line of allLines) {
    if (cur.length >= maxLinesPerSlide && line !== '') {
      slides.push(cur);
      cur = [line];
    } else if (cur.length === 0 && line === '') {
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

  const fullText = [opts.title.trim(), opts.body.trim()].filter(Boolean).join('\n\n');
  const measureCanvas = document.createElement('canvas');
  measureCanvas.width = width;
  measureCanvas.height = height;
  const mctx = measureCanvas.getContext('2d');
  if (!mctx) {
    throw new Error('Браузер не поддерживает Canvas 2D для генерации карточек');
  }

  // Подбираем комфортный кегль (от 54px до 40px); если текст длинный — режем на слайды.
  let chosenFontSize = 44;
  let pages: string[][] = [];
  for (const fs of [54, 48, 44, 40]) {
    mctx.font = `500 ${fs}px Onest, -apple-system, BlinkMacSystemFont, sans-serif`;
    const lineHeight = Math.round(fs * 1.44);
    const maxLines = Math.max(4, Math.floor(usableHeight / lineHeight));
    const candidate = paginateText(mctx, fullText, contentWidth, maxLines);
    chosenFontSize = fs;
    pages = candidate;
    if (candidate.length === 1) break;
  }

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
    ctx.fillText(opts.headerLabel.toUpperCase().slice(0, 42), padX, safeTop + 56);

    // Тонкая разделительная линия
    ctx.fillStyle = pal.line;
    ctx.fillRect(padX, safeTop + 82, contentWidth, 2);

    // Основной текст
    const lines = pages[idx];
    const lineHeight = Math.round(chosenFontSize * 1.44);
    let y = safeTop + 152;
    for (let li = 0; li < lines.length; li++) {
      const line = lines[li];
      if (!line) {
        y += Math.round(lineHeight * 0.65);
        continue;
      }
      const isHeadline = idx === 0 && li === 0 && opts.title.trim().length > 0;
      ctx.fillStyle = pal.ink;
      ctx.font = isHeadline
        ? `700 ${Math.round(chosenFontSize * 1.15)}px Geologica, Onest, sans-serif`
        : `500 ${chosenFontSize}px Onest, -apple-system, BlinkMacSystemFont, sans-serif`;
      ctx.fillText(line, padX, y);
      y += lineHeight;
    }

    // Подвал: ссылка на витрину и счётчик слайдов «1/2»
    const footerY = height - safeBottom + 10;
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
    const previewUrl = URL.createObjectURL(blob);
    slides.push({
      blob,
      previewUrl,
      width,
      height,
      theme: slideTheme,
      index: idx + 1,
      total: pages.length,
    });
  }

  return slides;
}
