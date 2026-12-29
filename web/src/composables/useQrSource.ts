import { ref } from 'vue';

const STORAGE_KEY = 'mp_qr_src';
const COOKIE_NAME = 'mp_qr_src';
const VALID_QR_RE = /^[a-z0-9_-]{3,48}$/;

function readCookie(name: string): string | null {
  if (typeof document === 'undefined') return null;
  const parts = document.cookie.split(';');
  for (const part of parts) {
    const [k, ...rest] = part.trim().split('=');
    if (k === name) {
      try {
        return decodeURIComponent(rest.join('='));
      } catch {
        return null;
      }
    }
  }
  return null;
}

function normalizeQrCode(raw: string | null | undefined): string | null {
  if (!raw) return null;
  const norm = raw.trim().toLowerCase();
  return VALID_QR_RE.test(norm) ? norm : null;
}

/**
 * Бессрочно сохраняет код QR-источника в localStorage и first-party cookie (без срока сброса).
 */
export function useQrSource() {
  const qrSource = ref<string | null>(null);

  function persist(code: string) {
    qrSource.value = code;
    try {
      localStorage.setItem(STORAGE_KEY, code);
    } catch {
      // ignore storage quota errors in restricted WebView
    }
    try {
      const secure = window.location.protocol === 'https:' ? '; Secure' : '';
      document.cookie = `${COOKIE_NAME}=${encodeURIComponent(code)}; Path=/; SameSite=Lax; Max-Age=315360000${secure}`;
    } catch {
      // ignore cookie errors
    }
  }

  function captureFromBrowser(): string | null {
    if (typeof window === 'undefined') return null;
    const params = new URLSearchParams(window.location.search);
    const fromQuery = normalizeQrCode(params.get('qr_src'));
    if (fromQuery) {
      persist(fromQuery);
      return fromQuery;
    }

    const fromCookie = normalizeQrCode(readCookie(COOKIE_NAME));
    if (fromCookie) {
      persist(fromCookie);
      return fromCookie;
    }

    try {
      const fromStorage = normalizeQrCode(localStorage.getItem(STORAGE_KEY));
      if (fromStorage) {
        qrSource.value = fromStorage;
        return fromStorage;
      }
    } catch {
      // ignore
    }
    return null;
  }

  return { qrSource, captureFromBrowser, persist };
}
