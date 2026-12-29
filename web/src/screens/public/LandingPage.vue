<template>
  <div class="landing">
    <header class="top-bar">
      <div class="brand">
        <span class="brand-mark" aria-hidden="true">
          <AppIcon name="store" :size="18" />
        </span>
        <span class="brand-name">Платформа мастеров</span>
      </div>
      <div class="top-actions">
        <RouterLink to="/login" class="login-link">Войти</RouterLink>
        <button
          type="button"
          class="theme-btn"
          :aria-label="theme === 'light' ? 'Включить тёмную тему' : 'Включить светлую тему'"
          @click="toggleTheme"
        >
          <AppIcon :name="theme === 'light' ? 'moon' : 'sun'" :size="16" />
          <span>{{ theme === 'light' ? 'Тёмная' : 'Светлая' }}</span>
        </button>
      </div>
    </header>

    <main class="container">
      <section class="hero">
        <div class="hero-copy">
          <h1 class="hero-title">Личная витрина за 3&nbsp;минуты и&nbsp;своя клиентская база без комиссии</h1>
          <p class="hero-lead">
            Бесплатный веб-инструмент для частных мастеров: изделия в&nbsp;наличии и&nbsp;на&nbsp;заказ, услуги и&nbsp;мастер-классы на&nbsp;одной странице, размеченные QR-коды для ярмарок и&nbsp;прямая оплата на&nbsp;ваши реквизиты.
          </p>
          <div class="hero-actions">
            <RouterLink to="/login" class="hero-cta">
              Создать витрину или войти
              <AppIcon name="arrow-right" :size="16" />
            </RouterLink>
            <BaseButton variant="secondary" size="md" @click="scrollToFeatures">
              Как устроена платформа
            </BaseButton>
          </div>
        </div>

        <aside class="status-panel" aria-label="Статус платформы">
          <div class="status-head">
            <span class="status-title">{{ health.status === 'offline' ? 'Сервис недоступен' : 'Сервис работает' }}</span>
            <StatusBadge
              :tone="health.status === 'ok' ? 'jade' : health.status === 'offline' ? 'danger' : 'warn'"
              :shape="health.status === 'ok' ? 'check' : 'dot'"
            >
              {{ health.status === 'ok' ? 'Готов' : health.status === 'offline' ? 'Недоступно' : 'Проверка...' }}
            </StatusBadge>
          </div>
          <dl class="status-grid">
            <div class="st-row">
              <dt>Версия</dt>
              <dd class="num">{{ health.version }}</dd>
            </div>
            <div class="st-row">
              <dt>Хранилище данных</dt>
              <dd>
                {{
                  health.status === 'loading'
                    ? 'Проверка...'
                    : health.database === 'ok'
                      ? 'Подключено'
                      : 'Тестовый режим'
                }}
              </dd>
            </div>
            <div class="st-row">
              <dt>Комиссия платформы</dt>
              <dd class="num is-jade">0 %</dd>
            </div>
          </dl>
        </aside>
      </section>

      <section id="features" class="pillars" aria-label="Возможности платформы">
        <article class="pillar">
          <div class="p-icon is-neutral"><AppIcon name="store" :size="20" /></div>
          <h2 class="p-title">
            <span>Единая витрина</span>
            <code class="slug-chip">/@slug</code>
          </h2>
          <p class="p-desc">
            Изделия, заказы, услуги и&nbsp;мастер-классы на&nbsp;одной странице с&nbsp;гибкими предоплатами.
          </p>
        </article>

        <article class="pillar">
          <div class="p-icon"><AppIcon name="qr" :size="20" /></div>
          <h2 class="p-title">Размеченные QR-коды</h2>
          <p class="p-desc">
            Отдельные QR для каждой ярмарки, визитки и упаковки. Метка источника закрепляется за клиентом в CRM бессрочно.
          </p>
        </article>

        <article class="pillar">
          <div class="p-icon"><AppIcon name="orders" :size="20" /></div>
          <h2 class="p-title">Заказы и прямая оплата</h2>
          <p class="p-desc">
            Реквизиты СБП и копеечная подсказка для ручной сверки, самовывоз или СДЭК и Почта России с оплатой доставки при получении.
          </p>
        </article>

        <article class="pillar">
          <div class="p-icon"><AppIcon name="users" :size="20" /></div>
          <h2 class="p-title">Своя CRM и бонусные баллы</h2>
          <p class="p-desc">
            Изолированная база клиентов, свободный экспорт в CSV и Excel в один клик, локальные бонусные баллы и короткие анонсы.
          </p>
        </article>
      </section>
    </main>

    <footer class="foot">
      <span>Платформа мастеров · 0 % комиссии · 152-ФЗ РФ</span>
      <span>Прямые продажи без посредников</span>
    </footer>
  </div>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue';
import { RouterLink } from 'vue-router';
import { fetchHealth } from '../../api/client';
import AppIcon from '../../ui/components/AppIcon.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';

const THEME_STORAGE_KEY = 'mp_theme';
const theme = ref<'light' | 'dark'>('light');
const health = reactive({
  status: 'loading',
  version: '0.1.0',
  database: 'not_configured',
});

function applyTheme(next: 'light' | 'dark') {
  theme.value = next;
  document.documentElement.setAttribute('data-theme', next);
  try {
    localStorage.setItem(THEME_STORAGE_KEY, next);
  } catch {
    // ignore storage restrictions
  }
}

function toggleTheme() {
  applyTheme(theme.value === 'light' ? 'dark' : 'light');
}

function scrollToFeatures() {
  const el = document.getElementById('features');
  el?.scrollIntoView({ behavior: 'smooth' });
}

onMounted(async () => {
  try {
    const saved = localStorage.getItem(THEME_STORAGE_KEY);
    if (saved === 'dark' || saved === 'light') {
      applyTheme(saved);
    }
  } catch {
    // ignore storage restrictions
  }

  try {
    const data = await fetchHealth();
    health.status = data.status ?? 'ok';
    health.version = data.version ?? '0.1.0';
    health.database = data.database ?? 'not_configured';
  } catch {
    health.status = 'offline';
  }
});
</script>

<style scoped>
.landing {
  min-height: 100vh;
  display: flex;
  flex-direction: column;
}

.top-bar {
  max-width: 1120px;
  width: 100%;
  margin: 0 auto;
  padding: 20px 20px 12px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.brand {
  display: inline-flex;
  align-items: center;
  gap: 10px;
}

.brand-mark {
  width: 36px;
  height: 36px;
  border-radius: 11px;
  background: var(--jade);
  color: var(--on-jade);
  display: grid;
  place-items: center;
}

.brand-name {
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.top-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.login-link {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 0 16px;
  border-radius: var(--r-pill);
  background: var(--primary);
  color: var(--on-primary);
  text-decoration: none;
  font-size: 13.5px;
  font-weight: 600;
}

.theme-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 44px;
  min-width: 44px;
  padding: 0 16px;
  border-radius: var(--r-pill);
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 600;
}

.container {
  max-width: 1120px;
  width: 100%;
  margin: 0 auto;
  padding: 28px 20px 56px;
  display: flex;
  flex-direction: column;
  gap: 32px;
  flex: 1;
}

.hero {
  display: grid;
  grid-template-columns: 1fr;
  gap: 24px;
  align-items: start;
}

@media (min-width: 880px) {
  .hero {
    grid-template-columns: 1.35fr 0.85fr;
    gap: 32px;
    align-items: center;
    padding-top: 16px;
  }
}

.hero-title {
  font-family: var(--font-display);
  font-size: clamp(28px, 4.2vw, 42px);
  font-weight: 700;
  line-height: 1.12;
  letter-spacing: -0.03em;
  text-wrap: balance;
}

.hero-lead {
  font-size: 16px;
  color: var(--ink-2);
  margin-top: 14px;
  max-width: 60ch;
  line-height: 1.55;
}

.hero-actions {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 12px;
  margin-top: 24px;
}

@media (min-width: 520px) {
  .hero-actions {
    flex-direction: row;
    align-items: center;
    flex-wrap: wrap;
    gap: 14px;
  }
}

.hero-cta {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  min-height: 44px;
  padding: 0 18px;
  border-radius: var(--r-s);
  background: var(--primary);
  color: var(--on-primary);
  text-decoration: none;
  font-size: 14px;
  font-weight: 600;
}

.api-link {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 0 18px;
  border-radius: var(--r-s);
  background: var(--surface);
  border: 1px solid var(--border-strong);
  color: var(--ink);
  text-decoration: none;
  font-size: 14px;
  font-weight: 600;
}

.status-panel {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 20px;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.status-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.status-title {
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 700;
}

.status-grid {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.st-row {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
  font-size: 13.5px;
}

.st-row dt {
  color: var(--ink-3);
}

.st-row dd {
  font-weight: 600;
  color: var(--ink);
}

.st-row dd.is-jade {
  color: var(--jade);
}

.pillars {
  display: grid;
  grid-template-columns: 1fr;
  gap: 16px;
}

@media (min-width: 720px) {
  .pillars {
    grid-template-columns: repeat(2, 1fr);
    gap: 18px;
  }
}

.pillar {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 20px;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.p-icon {
  width: 40px;
  height: 40px;
  border-radius: 12px;
  background: var(--jade-tint);
  color: var(--jade-ink);
  display: grid;
  place-items: center;
}

.p-icon.is-neutral {
  background: var(--surface-muted);
  color: var(--ink-2);
}

.p-title {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.slug-chip {
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 13px;
  font-weight: 600;
  padding: 2px 8px;
  border-radius: 8px;
  background: var(--surface-muted);
  color: var(--ink-2);
}

.p-desc {
  font-size: 14px;
  color: var(--ink-2);
  line-height: 1.5;
}

.foot {
  max-width: 1120px;
  width: 100%;
  margin: 0 auto;
  padding: 20px;
  border-top: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  font-size: 12.5px;
  color: var(--ink-3);
}
</style>
