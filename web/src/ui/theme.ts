import { onMounted, ref } from 'vue';

const THEME_STORAGE_KEY = 'mp_theme';

export function useTheme() {
  const theme = ref<'light' | 'dark'>('light');

  function applyTheme(next: 'light' | 'dark') {
    const root = document.documentElement;
    root.classList.add('theme-switching');
    theme.value = next;
    root.setAttribute('data-theme', next);
    // Принудительный reflow, чтобы переход цветов применился атомарно без отставания фона.
    void root.offsetHeight;
    requestAnimationFrame(() => {
      root.classList.remove('theme-switching');
    });
    try {
      localStorage.setItem(THEME_STORAGE_KEY, next);
    } catch {
      // ignore storage errors
    }
  }

  function toggleTheme() {
    applyTheme(theme.value === 'light' ? 'dark' : 'light');
  }

  onMounted(() => {
    try {
      const saved = localStorage.getItem(THEME_STORAGE_KEY);
      if (saved === 'dark' || saved === 'light') {
        applyTheme(saved);
        return;
      }
    } catch {
      // ignore
    }
    document.documentElement.setAttribute('data-theme', theme.value);
  });

  return { theme, applyTheme, toggleTheme };
}
