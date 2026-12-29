<template>
  <div class="account-page">
    <header class="top-bar">
      <RouterLink to="/" class="brand">
        <span class="brand-mark" aria-hidden="true">
          <AppIcon name="store" :size="18" />
        </span>
        <span class="brand-name">Платформа мастеров</span>
      </RouterLink>
      <div class="top-actions">
        <button
          type="button"
          class="theme-btn"
          :aria-label="theme === 'light' ? 'Включить тёмную тему' : 'Включить светлую тему'"
          @click="toggleTheme"
        >
          <AppIcon :name="theme === 'light' ? 'moon' : 'sun'" :size="16" />
          <span>{{ theme === 'light' ? 'Тёмная' : 'Светлая' }}</span>
        </button>
        <button type="button" class="logout-btn" @click="handleLogout">
          Выйти
        </button>
      </div>
    </header>

    <main v-if="auth.user" class="container">
      <section class="card profile-card">
        <div class="profile-head">
          <div>
            <h1 class="page-title">{{ auth.user.display_name }}</h1>
            <p class="page-sub">Единый аккаунт платформы · 0 % комиссии</p>
          </div>
          <StatusBadge
            :tone="auth.user.email_verified ? 'jade' : 'warn'"
            :shape="auth.user.email_verified ? 'check' : 'dot'"
          >
            {{ auth.user.email_verified ? 'Почта подтверждена' : 'Почта не подтверждена' }}
          </StatusBadge>
        </div>

        <dl class="meta-grid">
          <div class="meta-row">
            <dt>Электронная почта</dt>
            <dd>{{ auth.user.email ?? 'Не указана' }}</dd>
          </div>
          <div class="meta-row">
            <dt>Роль в системе</dt>
            <dd>{{ auth.user.role === 'operator' ? 'Оператор платформы' : 'Мастер и клиент' }}</dd>
          </div>
        </dl>
      </section>

      <section class="card">
        <h2 class="section-title">Согласия и защита данных (152-ФЗ РФ)</h2>
        <p class="section-sub">
          Все согласия сохраняются в неизменяемом журнале. Уведомления от мастеров можно отключить в&nbsp;один клик.
        </p>

        <div class="consent-toggle-row">
          <div>
            <div class="ct-title">Короткие анонсы от мастеров</div>
            <div class="ct-desc">Получать уведомления о новых изделиях и мастер-классах</div>
          </div>
          <button
            type="button"
            class="toggle-pill"
            :class="{ 'is-on': marketingGranted }"
            @click="toggleMarketingConsent"
          >
            {{ marketingGranted ? 'Включено' : 'Отключено' }}
          </button>
        </div>

        <ul class="consent-log">
          <li v-for="c in auth.consents" :key="c.id" class="consent-item">
            <span class="ci-name">
              {{ c.consent_type === 'pdn_152fz' ? 'Обработка ПДн (152-ФЗ)' : 'Анонсы мастеров' }}
            </span>
            <StatusBadge :tone="c.granted ? 'jade' : 'neutral'" :shape="c.granted ? 'check' : 'dot'">
              {{ c.granted ? 'Подтверждено' : 'Отозвано' }}
            </StatusBadge>
          </li>
        </ul>
      </section>

      <section class="card">
        <h2 class="section-title">Смена или подтверждение почты</h2>
        <form class="inline-form" @submit.prevent="handleEmailStep">
          <input
            v-model.trim="newEmail"
            type="email"
            required
            placeholder="new-email@example.ru"
            class="input"
          />
          <input
            v-if="emailStep === 'confirm'"
            v-model.trim="confirmCode"
            type="text"
            inputmode="numeric"
            maxlength="6"
            required
            placeholder="6-значный код"
            class="input num"
          />
          <BaseButton variant="secondary" size="md" type="submit">
            {{ emailStep === 'request' ? 'Отправить код' : 'Подтвердить почту' }}
          </BaseButton>
        </form>
        <p v-if="emailMessage" class="feedback">{{ emailMessage }}</p>
      </section>
    </main>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { RouterLink, useRouter } from 'vue-router';
import { ApiClientError } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';

const THEME_STORAGE_KEY = 'mp_theme';
const router = useRouter();
const auth = useAuthStore();

const theme = ref<'light' | 'dark'>('light');
const newEmail = ref('');
const confirmCode = ref('');
const emailStep = ref<'request' | 'confirm'>('request');
const emailMessage = ref('');

const marketingGranted = computed(() => {
  const latest = auth.consents.find((c) => c.consent_type === 'marketing_announcements');
  return latest ? latest.granted : false;
});

function applyTheme(next: 'light' | 'dark') {
  theme.value = next;
  document.documentElement.setAttribute('data-theme', next);
  try {
    localStorage.setItem(THEME_STORAGE_KEY, next);
  } catch {
    // ignore
  }
}

function toggleTheme() {
  applyTheme(theme.value === 'light' ? 'dark' : 'light');
}

async function toggleMarketingConsent() {
  await auth.updateConsent('marketing_announcements', !marketingGranted.value);
}

async function handleEmailStep() {
  emailMessage.value = '';
  try {
    if (emailStep.value === 'request') {
      const res = await auth.sendOtp(newEmail.value, 'verify_email');
      emailStep.value = 'confirm';
      emailMessage.value = res.sandbox_code
        ? `Код отправлен (тестовый код: ${res.sandbox_code})`
        : 'Код отправлен на указанную почту';
    } else {
      await auth.confirmEmail(newEmail.value, confirmCode.value);
      emailStep.value = 'request';
      confirmCode.value = '';
      emailMessage.value = 'Адрес электронной почты обновлён и подтверждён';
    }
  } catch (err) {
    emailMessage.value = err instanceof ApiClientError ? err.message : 'Ошибка операции';
  }
}

async function handleLogout() {
  await auth.logout();
  await router.push('/login');
}

onMounted(async () => {
  try {
    const saved = localStorage.getItem(THEME_STORAGE_KEY);
    if (saved === 'dark' || saved === 'light') {
      applyTheme(saved);
    }
  } catch {
    // ignore
  }
  const ok = await auth.loadSession();
  if (!ok) {
    await router.replace('/login');
  }
});
</script>

<style scoped>
.account-page {
  min-height: 100vh;
  display: flex;
  flex-direction: column;
}

.top-bar {
  max-width: 960px;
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
  text-decoration: none;
  color: var(--ink);
}

.brand-mark {
  width: 36px;
  height: 36px;
  border-radius: 11px;
  background: var(--primary);
  color: var(--on-primary);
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

.theme-btn,
.logout-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-pill);
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 600;
}

.container {
  max-width: 960px;
  width: 100%;
  margin: 0 auto;
  padding: 20px 20px 48px;
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 20px;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.profile-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 12px;
}

.page-title {
  font-family: var(--font-display);
  font-size: 24px;
  font-weight: 700;
  letter-spacing: -0.025em;
}

.page-sub,
.section-sub {
  font-size: 13.5px;
  color: var(--ink-2);
  line-height: 1.5;
}

.section-title {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
}

.meta-grid {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.meta-row {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  font-size: 14px;
  flex-wrap: wrap;
}

.meta-row dt {
  color: var(--ink-3);
}

.meta-row dd {
  font-weight: 600;
  color: var(--ink);
}

.consent-toggle-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  padding: 12px 14px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
  flex-wrap: wrap;
}

.ct-title {
  font-weight: 600;
  font-size: 14px;
}

.ct-desc {
  font-size: 12.5px;
  color: var(--ink-3);
}

.toggle-pill {
  min-height: 44px;
  padding: 0 16px;
  border-radius: var(--r-pill);
  border: 1px solid var(--border-strong);
  background: var(--surface);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 600;
}

.toggle-pill.is-on {
  background: var(--jade-tint);
  color: var(--jade-ink);
  border-color: transparent;
}

.consent-log {
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.consent-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 0;
  border-top: 1px solid var(--border);
  font-size: 13.5px;
}

.inline-form {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

@media (min-width: 640px) {
  .inline-form {
    flex-direction: row;
    align-items: center;
  }
}

.input {
  flex: 1;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--bg);
  color: var(--ink);
  font-size: 14.5px;
}

.feedback {
  font-size: 13px;
  color: var(--ink-2);
}
</style>
