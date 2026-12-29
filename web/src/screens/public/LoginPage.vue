<template>
  <div class="auth-page">
    <header class="top-bar">
      <RouterLink to="/" class="brand">
        <span class="brand-mark" aria-hidden="true">
          <AppIcon name="store" :size="18" />
        </span>
        <span class="brand-name">Платформа мастеров</span>
      </RouterLink>
      <button
        type="button"
        class="theme-btn"
        :aria-label="theme === 'light' ? 'Включить тёмную тему' : 'Включить светлую тему'"
        @click="toggleTheme"
      >
        <AppIcon :name="theme === 'light' ? 'moon' : 'sun'" :size="16" />
        <span class="theme-label">{{ theme === 'light' ? 'Тёмная' : 'Светлая' }}</span>
      </button>
    </header>

    <main class="auth-main">
      <section class="auth-card" aria-labelledby="login-heading">
        <div class="auth-head">
          <h1 id="login-heading" class="auth-title">Вход в единый аккаунт</h1>
          <p class="auth-sub">
            Один аккаунт для вашей витрины мастера и&nbsp;заказов у&nbsp;других мастеров.
          </p>
        </div>

        <form v-if="step === 'email'" class="auth-form" @submit.prevent="handleRequestOtp">
          <label class="field">
            <span class="field-label">Электронная почта</span>
            <input
              v-model.trim="email"
              type="email"
              name="email"
              autocomplete="email"
              required
              placeholder="name@example.ru"
              class="input"
            />
          </label>

          <p v-if="errorMessage" class="feedback is-error" role="alert">{{ errorMessage }}</p>
          <p v-if="infoMessage" class="feedback is-info">{{ infoMessage }}</p>

          <BaseButton variant="primary" size="md" :block="true" type="submit" :disabled="submitting">
            {{ submitting ? 'Отправляем код...' : 'Получить одноразовый код' }}
          </BaseButton>
        </form>

        <form v-else class="auth-form" @submit.prevent="handleVerifyOtp">
          <div class="sent-bar">
            <span>Код отправлен на <strong>{{ email }}</strong></span>
            <button type="button" class="link-btn" @click="step = 'email'">Изменить</button>
          </div>

          <p v-if="sandboxHint" class="feedback is-sandbox" data-testid="sandbox-otp-hint">
            Тестовый код: <strong class="num">{{ sandboxHint }}</strong>
          </p>

          <label class="field">
            <span class="field-label">6-значный код из письма</span>
            <input
              v-model.trim="otpCode"
              type="text"
              inputmode="numeric"
              autocomplete="one-time-code"
              maxlength="6"
              required
              placeholder="000000"
              class="input num code-input"
            />
          </label>

          <label class="field">
            <span class="field-label">Как вас называть (для нового аккаунта)</span>
            <input
              v-model.trim="displayName"
              type="text"
              autocomplete="name"
              maxlength="80"
              placeholder="Анна Соколова"
              class="input"
            />
          </label>

          <p v-if="errorMessage" class="feedback is-error" role="alert">{{ errorMessage }}</p>

          <BaseButton variant="primary" size="md" :block="true" type="submit" :disabled="submitting">
            {{ submitting ? 'Проверяем код...' : 'Подтвердить и войти' }}
          </BaseButton>
        </form>

        <div class="consents-box">
          <label class="check-row">
            <input
              v-model="consentPdn"
              data-testid="consent-pdn"
              type="checkbox"
              class="check-input"
            />
            <span class="check-text">
              Даю согласие на обработку персональных данных по&nbsp;<span class="nowrap">152&#8209;ФЗ&nbsp;РФ</span>
            </span>
          </label>

          <label class="check-row">
            <input
              v-model="consentMarketing"
              data-testid="consent-marketing"
              type="checkbox"
              class="check-input"
            />
            <span class="check-text">
              Согласен получать короткие анонсы от&nbsp;мастеров (отписка в&nbsp;один клик)
            </span>
          </label>
        </div>

        <div class="divider"><span>или войти через сервис</span></div>

        <div class="oauth-grid">
          <button type="button" class="oauth-btn" @click="handleOAuth('vk')">
            ВКонтакте ID
          </button>
          <button type="button" class="oauth-btn" @click="handleOAuth('yandex')">
            Яндекс ID
          </button>
          <button type="button" class="oauth-btn" @click="handleTelegramHint">
            Telegram
          </button>
        </div>

        <p class="legal-note">
          Вход по одноразовому коду на почту доступен сразу и&nbsp;подтверждает ваш email для уведомлений.
        </p>
      </section>
    </main>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { RouterLink, useRoute, useRouter } from 'vue-router';
import { ApiClientError, startOAuth } from '../../api/client';
import { useQrSource } from '../../composables/useQrSource';
import { useAuthStore } from '../../stores/authStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import { useTheme } from '../../ui/theme';

const route = useRoute();
const router = useRouter();
const auth = useAuthStore();
const { theme, toggleTheme } = useTheme();
const { captureFromBrowser } = useQrSource();

const step = ref<'email' | 'code'>('email');
const email = ref('');
const otpCode = ref('');
const displayName = ref('');
// 152-ФЗ РФ: согласия не могут быть предустановлены заранее — пользователь отмечает их явно.
const consentPdn = ref(false);
const consentMarketing = ref(false);
const sandboxHint = ref<string | null>(null);
const submitting = ref(false);
const errorMessage = ref('');
const infoMessage = ref('');

async function handleRequestOtp() {
  errorMessage.value = '';
  infoMessage.value = '';
  submitting.value = true;
  try {
    const res = await auth.sendOtp(email.value, 'login');
    sandboxHint.value = res.sandbox_code ?? null;
    step.value = 'code';
  } catch (err) {
    errorMessage.value =
      err instanceof ApiClientError ? err.message : 'Не удалось отправить код подтверждения';
  } finally {
    submitting.value = false;
  }
}

async function handleVerifyOtp() {
  errorMessage.value = '';
  submitting.value = true;
  try {
    await auth.loginByOtp({
      email: email.value,
      code: otpCode.value,
      display_name: displayName.value || undefined,
      consent_pdn: consentPdn.value,
      consent_marketing: consentMarketing.value,
      entry_point: 'email_otp_login',
    });
    await router.push('/app');
  } catch (err) {
    errorMessage.value =
      err instanceof ApiClientError ? err.message : 'Не удалось выполнить вход';
  } finally {
    submitting.value = false;
  }
}

async function handleOAuth(provider: 'vk' | 'yandex') {
  errorMessage.value = '';
  infoMessage.value = '';
  if (!consentPdn.value) {
    errorMessage.value =
      'Отметьте согласие на обработку персональных данных (152-ФЗ РФ) перед входом через сервис.';
    return;
  }
  try {
    const qrSrc = captureFromBrowser() ?? undefined;
    const res = await startOAuth(provider, {
      qrSrc,
      consentPdn: consentPdn.value,
      consentMarketing: consentMarketing.value,
    });
    if (res.configured && res.auth_url) {
      window.location.href = res.auth_url;
      return;
    }
    const label = provider === 'vk' ? 'ВКонтакте ID' : 'Яндекс ID';
    infoMessage.value = `Вход через ${label} подключается оператором. Сейчас доступен мгновенный вход по одноразовому коду на почту.`;
  } catch (err) {
    errorMessage.value =
      err instanceof ApiClientError ? err.message : 'Не удалось запустить вход через сервис';
  }
}

function handleTelegramHint() {
  errorMessage.value = '';
  infoMessage.value =
    'Вход через Telegram Login активируется после подключения токена бота оператором. Сейчас доступен вход по коду на почту.';
}

onMounted(async () => {
  const oauthError = typeof route.query.oauth_error === 'string' ? route.query.oauth_error : '';
  if (oauthError === 'consent_required') {
    errorMessage.value =
      'Для регистрации отметьте согласие на обработку персональных данных (152-ФЗ РФ).';
  } else if (oauthError === 'blocked') {
    errorMessage.value = 'Аккаунт ограничен оператором платформы.';
  } else if (oauthError) {
    errorMessage.value =
      'Не удалось завершить вход через внешний сервис. Воспользуйтесь входом по коду на почту.';
  }
  if (await auth.loadSession()) {
    await router.replace('/app');
  }
});
</script>

<style scoped>
.auth-page {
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
  flex-shrink: 0;
}

.brand-name {
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 700;
  letter-spacing: -0.02em;
  white-space: nowrap;
}

.theme-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 44px;
  min-width: 44px;
  padding: 0 12px;
  border-radius: var(--r-s);
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 600;
}

.theme-label {
  display: none;
}

@media (min-width: 480px) {
  .theme-btn {
    padding: 0 14px;
  }
  .theme-label {
    display: inline;
  }
}

.auth-main {
  flex: 1;
  display: grid;
  place-items: center;
  padding: 24px 20px 48px;
}

.auth-card {
  width: 100%;
  max-width: 440px;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 24px;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.auth-head {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.auth-title {
  font-family: var(--font-display);
  font-size: 24px;
  font-weight: 700;
  line-height: 1.2;
  letter-spacing: -0.025em;
}

.auth-sub {
  font-size: 14px;
  color: var(--ink-2);
  line-height: 1.5;
}

.auth-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.field-label {
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-2);
}

.input {
  width: 100%;
  min-height: 46px;
  padding: 0 14px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface-muted);
  color: var(--ink);
  font-size: 15px;
}

.input:focus {
  outline: 2px solid var(--jade);
  outline-offset: 1px;
  border-color: var(--jade);
}

.code-input {
  letter-spacing: 0.22em;
  font-size: 18px;
  font-weight: 700;
}

.sent-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  font-size: 13.5px;
  color: var(--ink-2);
  padding: 8px 12px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
}

.link-btn {
  display: inline-flex;
  align-items: center;
  color: var(--ink);
  font-weight: 600;
  font-size: 13px;
  text-decoration: underline;
  min-height: 44px;
  padding: 0 8px;
}

.consents-box {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px 14px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
}

.nowrap {
  white-space: nowrap;
}

.check-row {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  cursor: pointer;
}

.check-input {
  width: 20px;
  height: 20px;
  margin-top: 2px;
  accent-color: var(--jade);
  flex-shrink: 0;
}

.check-text {
  font-size: 13px;
  color: var(--ink-2);
  line-height: 1.45;
}

.feedback {
  font-size: 13px;
  line-height: 1.45;
  padding: 10px 12px;
  border-radius: var(--r-s);
}

.feedback.is-error {
  background: var(--danger-tint);
  color: var(--danger);
}

.feedback.is-info {
  background: var(--info-tint);
  color: var(--info);
}

.feedback.is-sandbox {
  background: var(--jade-tint);
  color: var(--jade-ink);
}

.divider {
  display: flex;
  align-items: center;
  gap: 12px;
  font-size: 12.5px;
  color: var(--ink-3);
}

.divider::before,
.divider::after {
  content: '';
  flex: 1;
  height: 1px;
  background: var(--border);
}

.oauth-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 8px;
}

@media (min-width: 480px) {
  .oauth-grid {
    grid-template-columns: repeat(3, 1fr);
  }
}

.oauth-btn {
  min-height: 44px;
  padding: 0 12px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
  border: 1px solid var(--border);
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 600;
  white-space: nowrap;
}

.legal-note {
  font-size: 12px;
  color: var(--ink-3);
  line-height: 1.45;
  text-align: center;
}
</style>
