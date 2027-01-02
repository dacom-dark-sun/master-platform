<template>
  <AppShell title="Профиль и настройки" mobile-title="Профиль" mode="master">
    <div v-if="auth.user" class="settings-stack">
      <p v-if="pageError" class="feedback is-error" role="alert">{{ pageError }}</p>
      <p v-if="pageSuccess" class="feedback is-ok" role="status">{{ pageSuccess }}</p>

      <!-- 1. Единый аккаунт -->
      <section class="card">
        <div class="profile-head">
          <div>
            <h1 class="page-title">{{ auth.user.display_name }}</h1>
            <p class="page-sub">Единый аккаунт платформы · <span class="num">0 %</span> комиссии</p>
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

        <div class="account-actions">
          <RouterLink to="/app/master/showcase" class="mode-link">Кабинет мастера</RouterLink>
          <RouterLink to="/app/client/masters" class="mode-link">Кабинет клиента</RouterLink>
          <RouterLink
            v-if="auth.user.role === 'operator'"
            to="/admin"
            class="mode-link"
            data-testid="operator-panel-link"
          >
            Панель оператора
          </RouterLink>
          <BaseButton variant="secondary" size="sm" @click="handleLogout">
            Выйти из аккаунта
          </BaseButton>
        </div>
      </section>

      <!-- 2. Настройки витрины, оплаты, получения и бонусного баланса (единый экран без каталога модулей) -->
      <section class="card">
        <div class="section-head">
          <h2 class="section-title">Настройки витрины и приёма заявок</h2>
          <p class="section-sub">
            Все параметры витрины, прямых реквизитов, самовывоза, доставки и&nbsp;бонусных баллов управляются в&nbsp;одном месте.
          </p>
        </div>

        <form class="form-grid" @submit.prevent="handleSaveMasterSettings">
          <div class="two-cols">
            <label class="field">
              <span class="field-label">Название витрины</span>
              <input v-model.trim="settingsForm.display_name" type="text" maxlength="80" required class="input" />
            </label>
            <label class="field">
              <span class="field-label">Адрес витрины (/@slug)</span>
              <input v-model.trim="settingsForm.slug" type="text" maxlength="48" required class="input" />
            </label>
          </div>

          <div class="two-cols">
            <label class="field">
              <span class="field-label">Направление</span>
              <input v-model.trim="settingsForm.specialty" type="text" maxlength="120" class="input" />
            </label>
            <label class="field">
              <span class="field-label">Город</span>
              <input v-model.trim="settingsForm.city" type="text" maxlength="80" class="input" />
            </label>
          </div>

          <label class="field">
            <span class="field-label">О мастерской</span>
            <textarea v-model.trim="settingsForm.bio" rows="2" maxlength="1000" class="input textarea"></textarea>
          </label>

          <div class="group-divider">Видимость и поисковая индексация</div>
          <div class="toggle-grid">
            <label class="check-row">
              <input v-model="settingsForm.is_published" type="checkbox" class="check-input" />
              <span class="check-text">Витрина открыта по прямой ссылке</span>
            </label>
            <label class="check-row">
              <input v-model="settingsForm.is_indexed" type="checkbox" class="check-input" />
              <span class="check-text">Разрешить индексацию в поиске (Яндекс / Google)</span>
            </label>
            <label class="check-row">
              <input v-model="settingsForm.require_client_email" type="checkbox" class="check-input" />
              <span class="check-text">Запрашивать email клиента при регистрации</span>
            </label>
          </div>

          <div class="group-divider">Прямая оплата на реквизиты мастера (0 % комиссии)</div>
          <div class="two-cols">
            <label class="field">
              <span class="field-label">Телефон для СБП</span>
              <input v-model.trim="settingsForm.payment_sbp_phone" type="text" placeholder="+7 999 000-00-00" class="input num" />
            </label>
            <label class="field">
              <span class="field-label">Банк или карта/счёт</span>
              <input v-model.trim="settingsForm.payment_card_hint" type="text" placeholder="Т-Банк · Анна С." class="input" />
            </label>
          </div>
          <label class="field">
            <span class="field-label">Комментарий к оплате</span>
            <input v-model.trim="settingsForm.payment_note" type="text" placeholder="После перевода нажмите «Я оплатил»" class="input" />
          </label>
          <label class="check-row">
            <input v-model="settingsForm.kopek_hint_enabled" type="checkbox" class="check-input" />
            <span class="check-text">Добавлять подсказку копеек к сумме для удобной ручной сверки</span>
          </label>

          <div class="group-divider">Самовывоз и доставка</div>
          <label class="check-row">
            <input v-model="settingsForm.pickup_enabled" type="checkbox" class="check-input" />
            <span class="check-text">Доступен самовывоз</span>
          </label>
          <div v-if="settingsForm.pickup_enabled" class="two-cols">
            <label class="field">
              <span class="field-label">Адрес самовывоза</span>
              <input v-model.trim="settingsForm.pickup_address" type="text" placeholder="ул. Покровка, 14" class="input" />
            </label>
            <label class="field">
              <span class="field-label">График и контакт для договорённости</span>
              <input v-model.trim="settingsForm.pickup_schedule" type="text" placeholder="Вт–Сб 12:00–20:00, тел. +7..." class="input" />
            </label>
          </div>
          <div class="toggle-grid">
            <label class="check-row">
              <input v-model="settingsForm.delivery_cdek_enabled" type="checkbox" class="check-input" />
              <span class="check-text">СДЭК (доставка оплачивается отдельно при получении)</span>
            </label>
            <label class="check-row">
              <input v-model="settingsForm.delivery_post_enabled" type="checkbox" class="check-input" />
              <span class="check-text">Почта России (доставка оплачивается отдельно при получении)</span>
            </label>
          </div>

          <div class="group-divider">Бонусный баланс мастера</div>
          <label class="check-row">
            <input v-model="settingsForm.bonus_enabled" type="checkbox" class="check-input" />
            <span class="check-text">Включить локальные бонусные баллы мастера</span>
          </label>
          <div v-if="settingsForm.bonus_enabled" class="three-cols">
            <label class="field">
              <span class="field-label">Приветственные баллы</span>
              <input v-model.number="settingsForm.bonus_welcome_points" type="number" min="0" max="10000" class="input num" />
            </label>
            <label class="field">
              <span class="field-label">Начисление с покупки, %</span>
              <input v-model.number="settingsForm.bonus_percent" type="number" min="0" max="30" class="input num" />
            </label>
            <label class="field">
              <span class="field-label">Макс. списание, %</span>
              <input v-model.number="settingsForm.bonus_max_redeem_percent" type="number" min="0" max="50" class="input num" />
            </label>
          </div>

          <div class="form-actions">
            <BaseButton variant="primary" size="md" type="submit" :disabled="savingSettings">
              {{ savingSettings ? 'Сохраняем...' : 'Сохранить настройки' }}
            </BaseButton>
          </div>
        </form>
      </section>

      <!-- 3. Каналы уведомлений (Email, боты Telegram / ВКонтакте / MAX, PWA Push) -->
      <section class="card" data-testid="notification-channels-card">
        <div class="section-head">
          <h2 class="section-title">Каналы уведомлений</h2>
          <p class="section-sub">
            Подключите удобные каналы для уведомлений о заказах и коротких анонсов. Для мессенджеров откройте бота и нажмите «Старт».
          </p>
        </div>

        <ul class="channel-list">
          <li
            v-for="ch in channelItems"
            :key="ch.channel_type"
            class="channel-row"
            :data-testid="`channel-row-${ch.channel_type}`"
          >
            <div class="ch-copy">
              <div class="ch-head">
                <span class="ch-name">{{ ch.label }}</span>
                <StatusBadge
                  :tone="ch.is_enabled ? 'jade' : ch.is_connected ? 'neutral' : 'warn'"
                  :shape="ch.is_enabled ? 'check' : ch.is_connected ? 'ring' : 'dot'"
                >
                  {{
                    ch.is_enabled
                      ? 'Включён'
                      : ch.is_connected
                        ? 'Выключен'
                        : 'Не подключён'
                  }}
                </StatusBadge>
              </div>
              <p class="ch-desc">{{ ch.hint }}</p>
            </div>

            <div class="ch-actions">
              <BaseButton
                v-if="ch.kind === 'bot' && !ch.is_connected"
                variant="secondary"
                size="sm"
                :data-testid="`connect-${ch.channel_type}-btn`"
                @click="openBotBind(ch.channel_type as 'telegram' | 'vk' | 'max')"
              >
                Подключить бота
              </BaseButton>
              <BaseButton
                v-else-if="ch.kind === 'push' && !ch.is_connected"
                variant="secondary"
                size="sm"
                data-testid="connect-web-push-btn"
                @click="handleConnectWebPush"
              >
                Включить Push
              </BaseButton>
              <button
                v-else-if="ch.is_connected"
                type="button"
                role="switch"
                :aria-checked="ch.is_enabled"
                class="switch-btn"
                :class="{ 'is-on': ch.is_enabled }"
                :data-testid="`toggle-${ch.channel_type}-btn`"
                @click="handleToggleChannel(ch.channel_type, !ch.is_enabled)"
              >
                <span class="switch-track"><span class="switch-thumb"></span></span>
                <span class="switch-text">{{ ch.is_enabled ? 'Вкл' : 'Выкл' }}</span>
              </button>
              <span v-else class="ch-action-note">Подтвердите почту ниже</span>
            </div>
          </li>
        </ul>
      </section>

      <!-- 4. Согласия и защита данных (152-ФЗ РФ) -->
      <section class="card">
        <h2 class="section-title">Согласия и защита данных <span class="nowrap">(152&#8209;ФЗ&nbsp;РФ)</span></h2>
        <p class="section-sub">
          Согласия фиксируются с датой, версией документа и точкой входа. Анонсы мастеров можно отключить в&nbsp;один клик.
        </p>

        <div class="consent-toggle-row">
          <div class="ct-copy">
            <div class="ct-title">Короткие анонсы от мастеров</div>
            <div class="ct-desc">Уведомления о новых изделиях и мастер-классах</div>
          </div>
          <button
            type="button"
            role="switch"
            :aria-checked="marketingGranted"
            class="switch-btn"
            :class="{ 'is-on': marketingGranted }"
            @click="toggleMarketingConsent"
          >
            <span class="switch-track"><span class="switch-thumb"></span></span>
            <span class="switch-text">{{ marketingGranted ? 'Вкл' : 'Выкл' }}</span>
          </button>
        </div>

        <ul class="consent-log">
          <li v-for="c in auth.consents" :key="c.id" class="consent-item">
            <div class="ci-meta">
              <span class="ci-name">
                {{ c.consent_type === 'pdn_152fz' ? 'Обработка ПДн (152-ФЗ)' : 'Анонсы мастеров' }}
              </span>
              <span class="ci-sub num">{{ formatConsentDate(c.created_at) }}</span>
              <span class="ci-sub">{{ c.document_version }} · {{ formatEntryPoint(c.entry_point) }}</span>
            </div>
            <StatusBadge :tone="c.granted ? 'jade' : 'neutral'" :shape="c.granted ? 'check' : 'dot'">
              {{ c.granted ? 'Подтверждено' : 'Отозвано' }}
            </StatusBadge>
          </li>
        </ul>
      </section>

      <!-- 4. Экспорт клиентской базы (CRM) — строго в Профиле и настройках -->
      <section v-if="showcase.profile" class="card">
        <h2 class="section-title">Экспорт клиентской базы (CRM)</h2>
        <p class="section-desc">
          Выгрузите полную базу ваших клиентов, заметок, источников QR и&nbsp;бонусных балансов в&nbsp;один клик.
        </p>
        <div class="export-row">
          <a
            :href="clientsExportUrl('csv')"
            download="clients-export.csv"
            class="export-btn"
            data-testid="export-csv-link"
          >
            <AppIcon name="download" :size="16" />
            Скачать CSV (UTF-8)
          </a>
          <a
            :href="clientsExportUrl('xlsx')"
            download="clients-export.xlsx"
            class="export-btn is-primary"
            data-testid="export-xlsx-link"
          >
            <AppIcon name="download" :size="16" />
            Скачать Excel (.xlsx)
          </a>
        </div>
      </section>

      <!-- 5. Смена или подтверждение почты -->
      <section class="card">
        <h2 class="section-title">Смена или подтверждение почты</h2>
        <form class="inline-form" @submit.prevent="handleEmailStep">
          <input
            v-model.trim="newEmail"
            type="email"
            required
            aria-label="Новый адрес электронной почты"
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
            aria-label="6-значный код подтверждения почты"
            placeholder="6-значный код"
            class="input num"
          />
          <BaseButton variant="secondary" size="md" type="submit">
            {{ emailStep === 'request' ? 'Отправить код' : 'Подтвердить почту' }}
          </BaseButton>
        </form>
        <p v-if="emailMessage" class="feedback">{{ emailMessage }}</p>
      </section>

      <!-- 6. API-токены для интеграций и ИИ-агента -->
      <section v-if="showcase.profile" class="card" data-testid="api-tokens-card">
        <div class="section-row-head">
          <div class="section-head">
            <h2 class="section-title">API-токены для интеграций и ИИ-агента</h2>
            <p class="section-sub">
              Bearer-токены с выбранными правами для внешних инструментов. Массовые анонсы всегда требуют личного подтверждения мастера.
            </p>
          </div>
          <BaseButton
            variant="secondary"
            size="sm"
            data-testid="create-api-token-btn"
            @click="openTokenSheet"
          >
            <AppIcon name="plus" :size="15" />
            Выпустить токен
          </BaseButton>
        </div>

        <div v-if="newlyIssuedToken" class="token-reveal-box" data-testid="new-api-token-reveal">
          <div class="token-reveal-head">
            <strong>Новый токен показан один раз — сохраните его сейчас</strong>
            <BaseButton variant="secondary" size="sm" @click="copyIssuedToken">
              <AppIcon name="copy" :size="14" />
              {{ tokenCopied ? 'Скопировано' : 'Копировать' }}
            </BaseButton>
          </div>
          <code class="token-code num">{{ newlyIssuedToken }}</code>
        </div>

        <p v-if="operatorStore.tokens.length === 0" class="section-sub">
          Активных API-токенов пока нет.
        </p>

        <ul v-else class="token-list">
          <li v-for="tok in operatorStore.tokens" :key="tok.id" class="token-row">
            <div class="ch-copy">
              <div class="ch-head">
                <span class="ch-name">{{ tok.name }}</span>
                <span class="token-prefix num">{{ tok.prefix }}...</span>
                <StatusBadge
                  :tone="tok.revoked_at ? 'neutral' : 'jade'"
                  :shape="tok.revoked_at ? 'ring' : 'check'"
                >
                  {{ tok.revoked_at ? 'Отозван' : 'Активен' }}
                </StatusBadge>
              </div>
              <p class="ch-desc num">{{ tok.scopes.join(', ') }}</p>
            </div>
            <BaseButton
              v-if="!tok.revoked_at"
              variant="secondary"
              size="sm"
              @click="handleRevokeToken(tok.id)"
            >
              Отозвать
            </BaseButton>
          </li>
        </ul>
      </section>

      <!-- 7. Удаление аккаунта и ПДн (152-ФЗ РФ) -->
      <section v-if="auth.user.role !== 'operator'" class="card">
        <div class="section-head">
          <h2 class="section-title">Удаление аккаунта и ПДн <span class="nowrap">(152&#8209;ФЗ&nbsp;РФ)</span></h2>
          <p class="section-sub">
            Вы можете немедленно отозвать все сессии и обезличить свои персональные данные. Числовая статистика завершённых заказов сохраняется у мастеров без ваших контактов.
          </p>
        </div>
        <div class="danger-actions">
          <BaseButton
            variant="danger"
            size="sm"
            data-testid="open-delete-account-btn"
            @click="deleteAccountOpen = true"
          >
            Удалить аккаунт и ПДн
          </BaseButton>
        </div>
      </section>
    </div>

    <!-- Шторка выпуска API-токена -->
    <BottomSheet :open="tokenSheetOpen" title="Новый API-токен" @close="tokenSheetOpen = false">
      <form class="form-grid" @submit.prevent="handleIssueToken">
        <label class="field">
          <span class="field-label">Название интеграции или агента</span>
          <input
            v-model.trim="tokenForm.name"
            data-testid="api-token-name-input"
            type="text"
            minlength="2"
            maxlength="80"
            required
            placeholder="ИИ-ассистент мастерской"
            class="input"
          />
        </label>

        <div class="field">
          <span class="field-label">Разрешения (scopes)</span>
          <div class="scope-grid">
            <label v-for="sc in availableScopes" :key="sc" class="check-row">
              <input
                v-model="tokenForm.scopes"
                type="checkbox"
                :value="sc"
                class="check-input"
              />
              <span class="check-text num">{{ sc }}</span>
            </label>
          </div>
        </div>

        <p v-if="tokenFormError" class="feedback is-error" role="alert">{{ tokenFormError }}</p>

        <div class="form-actions">
          <BaseButton variant="secondary" size="md" type="button" @click="tokenSheetOpen = false">
            Отмена
          </BaseButton>
          <BaseButton
            variant="primary"
            size="md"
            type="submit"
            :disabled="issuingToken"
            data-testid="api-token-submit-btn"
          >
            {{ issuingToken ? 'Выпускаем...' : 'Выпустить токен' }}
          </BaseButton>
        </div>
      </form>
    </BottomSheet>

    <!-- Шторка подтверждения удаления ПДн по 152-ФЗ -->
    <BottomSheet
      :open="deleteAccountOpen"
      title="Удалить аккаунт и ПДн?"
      @close="deleteAccountOpen = false"
    >
      <div class="bind-sheet">
        <p class="section-sub">
          Действие необратимо: все активные сессии, почта, телефон, каналы уведомлений и&nbsp;витрина будут удалены или обезличены по&nbsp;требованиям 152&#8209;ФЗ&nbsp;РФ.
        </p>
        <div class="bind-actions">
          <BaseButton variant="secondary" size="md" @click="deleteAccountOpen = false">
            Отмена
          </BaseButton>
          <BaseButton
            variant="danger"
            size="md"
            :disabled="deletingAccount"
            data-testid="confirm-delete-account-btn"
            @click="handleSelfDeleteAccount"
          >
            {{ deletingAccount ? 'Удаляем...' : 'Подтвердить удаление' }}
          </BaseButton>
        </div>
      </div>
    </BottomSheet>

    <!-- Шторка подключения бота мессенджера -->
    <BottomSheet
      :open="bindModal !== null"
      :title="bindModalTitle"
      @close="bindModal = null"
    >
      <div v-if="bindModal" class="bind-sheet">
        <p class="section-sub">
          Перейдите по персональной ссылке в бот <strong>{{ bindModal.bot_handle }}</strong> и нажмите «Старт». Ссылка действует 15 минут.
        </p>

        <div class="bind-link-box">
          <span class="bind-link-text num">{{ bindModal.deep_link }}</span>
        </div>

        <div class="bind-actions">
          <a
            :href="bindModal.deep_link"
            target="_blank"
            rel="noopener noreferrer"
            class="export-btn is-primary"
          >
            <AppIcon name="link" :size="15" />
            Открыть бота
          </a>
          <BaseButton variant="secondary" size="md" type="button" @click="copyBindLink">
            <AppIcon name="copy" :size="15" />
            {{ bindCopied ? 'Скопировано' : 'Копировать ссылку' }}
          </BaseButton>
          <BaseButton variant="secondary" size="md" type="button" @click="refreshChannelsAfterBind">
            Проверить статус
          </BaseButton>
        </div>
      </div>
    </BottomSheet>
  </AppShell>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue';
import { RouterLink, useRouter } from 'vue-router';
import {
  ApiClientError,
  clientsExportUrl,
  selfDeleteAccount,
  type StartBindChannelResponse,
} from '../../api/client';
import { useAuthStore } from '../../stores/authStore';
import { useCrmStore } from '../../stores/crmStore';
import { useMessagingStore } from '../../stores/messagingStore';
import { useOperatorStore } from '../../stores/operatorStore';
import { useOrdersStore } from '../../stores/ordersStore';
import { useQrStore } from '../../stores/qrStore';
import { useRealtimeStore } from '../../stores/realtimeStore';
import { useShowcaseStore } from '../../stores/showcaseStore';
import { useSocialStore } from '../../stores/socialStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import AppShell from '../../ui/components/AppShell.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import BottomSheet from '../../ui/components/BottomSheet.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';

const router = useRouter();
const auth = useAuthStore();
const showcase = useShowcaseStore();
const qrStore = useQrStore();
const ordersStore = useOrdersStore();
const crmStore = useCrmStore();
const messagingStore = useMessagingStore();
const operatorStore = useOperatorStore();
const socialStore = useSocialStore();
const realtimeStore = useRealtimeStore();

const newEmail = ref('');
const confirmCode = ref('');
const emailStep = ref<'request' | 'confirm'>('request');
const emailMessage = ref('');
const pageError = ref('');
const pageSuccess = ref('');
const savingSettings = ref(false);
const bindModal = ref<StartBindChannelResponse | null>(null);
const bindCopied = ref(false);
const tokenSheetOpen = ref(false);
const issuingToken = ref(false);
const tokenFormError = ref('');
const newlyIssuedToken = ref('');
const tokenCopied = ref(false);
const deleteAccountOpen = ref(false);
const deletingAccount = ref(false);

const tokenForm = reactive<{ name: string; scopes: string[] }>({
  name: '',
  scopes: ['showcase:read', 'orders:read', 'crm:read'],
});

const DEFAULT_SCOPES = [
  'account:read',
  'showcase:read',
  'showcase:write',
  'qr:read',
  'qr:write',
  'orders:read',
  'orders:write',
  'crm:read',
  'crm:write',
  'announcements:read',
  'social:read',
  'social:draft',
  'social:write',
];

const availableScopes = computed(() =>
  operatorStore.allowedScopes.length > 0 ? operatorStore.allowedScopes : DEFAULT_SCOPES
);

const settingsForm = reactive({
  slug: '',
  display_name: '',
  specialty: '',
  bio: '',
  city: '',
  is_indexed: true,
  is_published: true,
  payment_sbp_phone: '',
  payment_card_hint: '',
  payment_note: '',
  kopek_hint_enabled: false,
  pickup_enabled: true,
  pickup_address: '',
  pickup_schedule: '',
  pickup_contact: '',
  delivery_cdek_enabled: true,
  delivery_post_enabled: true,
  bonus_enabled: true,
  bonus_welcome_points: 100,
  bonus_percent: 5,
  bonus_max_redeem_percent: 30,
  require_client_email: false,
});

const marketingGranted = computed(() => {
  const latest = auth.consents.find((c) => c.consent_type === 'marketing_announcements');
  return latest ? latest.granted : false;
});

const CHANNEL_META: Record<
  string,
  { label: string; hint: string; kind: 'email' | 'bot' | 'push' }
> = {
  email: {
    label: 'Электронная почта (Email)',
    hint: 'Уведомления о заказах и короткие анонсы на подтверждённую почту',
    kind: 'email',
  },
  telegram: {
    label: 'Telegram-бот',
    hint: 'Мгновенные сообщения в Telegram после запуска бота по персональной ссылке',
    kind: 'bot',
  },
  vk: {
    label: 'ВКонтакте',
    hint: 'Уведомления от сообщества ВКонтакте после подтверждения в диалоге',
    kind: 'bot',
  },
  max: {
    label: 'MAX',
    hint: 'Уведомления через бота мессенджера MAX после перехода по ссылке',
    kind: 'bot',
  },
  web_push: {
    label: 'Push-уведомления (PWA)',
    hint: 'Уведомления в браузере или установленном веб-приложении на этом устройстве',
    kind: 'push',
  },
};

const channelItems = computed(() => {
  const order = ['email', 'telegram', 'vk', 'max', 'web_push'];
  return order.map((type) => {
    const state = messagingStore.channels.find((c) => c.channel_type === type);
    const meta = CHANNEL_META[type];
    return {
      channel_type: type,
      label: meta.label,
      hint: meta.hint,
      kind: meta.kind,
      is_connected: state?.is_connected ?? false,
      is_enabled: state?.is_enabled ?? false,
    };
  });
});

const bindModalTitle = computed(() => {
  if (!bindModal.value) return 'Подключение бота';
  return CHANNEL_META[bindModal.value.channel_type]?.label ?? 'Подключение бота';
});

async function openBotBind(channel: 'telegram' | 'vk' | 'max') {
  pageError.value = '';
  bindCopied.value = false;
  try {
    bindModal.value = await messagingStore.startBotBind(channel);
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось создать ссылку подключения';
  }
}

async function copyBindLink() {
  if (!bindModal.value) return;
  try {
    await navigator.clipboard.writeText(bindModal.value.deep_link);
    bindCopied.value = true;
  } catch {
    bindCopied.value = false;
  }
}

async function refreshChannelsAfterBind() {
  pageError.value = '';
  try {
    await messagingStore.loadChannels();
    const target = bindModal.value?.channel_type;
    const ch = messagingStore.channels.find((c) => c.channel_type === target);
    if (ch?.is_connected) {
      bindModal.value = null;
      pageSuccess.value = 'Канал уведомлений успешно подключён';
    } else {
      pageError.value = 'Бот ещё не получил команду «Старт». Нажмите «Старт» в мессенджере и повторите проверку.';
    }
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось обновить статус канала';
  }
}

async function handleToggleChannel(channel: string, enabled: boolean) {
  pageError.value = '';
  pageSuccess.value = '';
  try {
    await messagingStore.setChannelEnabled(channel, enabled);
    pageSuccess.value = enabled ? 'Канал уведомлений включён' : 'Канал уведомлений выключен';
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось переключить канал';
  }
}

async function handleConnectWebPush() {
  pageError.value = '';
  pageSuccess.value = '';
  if (typeof window === 'undefined' || !('Notification' in window) || !('serviceWorker' in navigator)) {
    pageError.value = 'Этот браузер не поддерживает Push-уведомления';
    return;
  }
  try {
    const perm = await Notification.requestPermission();
    if (perm !== 'granted') {
      pageError.value = 'Разрешите показ уведомлений в настройках браузера';
      return;
    }
    const reg = await navigator.serviceWorker.ready;
    if (!reg.pushManager || !messagingStore.vapidPublicKey) {
      pageError.value = 'Push-ключ сервера ещё не настроен для этого окружения';
      return;
    }
    const sub = await reg.pushManager.subscribe({
      userVisibleOnly: true,
      applicationServerKey: messagingStore.vapidPublicKey,
    });
    const json = sub.toJSON();
    if (!json.endpoint || !json.keys?.p256dh || !json.keys?.auth) {
      pageError.value = 'Браузер вернул неполную подписку Push';
      return;
    }
    await messagingStore.saveWebPush({
      endpoint: json.endpoint,
      p256dh: json.keys.p256dh,
      auth: json.keys.auth,
    });
    pageSuccess.value = 'Push-уведомления включены';
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось подключить Push-уведомления';
  }
}

const dateFormatter = new Intl.DateTimeFormat('ru-RU', {
  dateStyle: 'medium',
  timeStyle: 'short',
});

function formatConsentDate(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : dateFormatter.format(d);
}

const ENTRY_POINT_LABELS: Record<string, string> = {
  email_otp_login: 'вход по коду на почту',
  email_otp_registration: 'регистрация по коду на почту',
  account_settings: 'настройки аккаунта',
  oauth_vk: 'вход через ВКонтакте ID',
  oauth_yandex: 'вход через Яндекс ID',
  telegram_login: 'вход через Telegram',
  dev_sandbox: 'тестовый вход',
};

function formatEntryPoint(raw: string): string {
  return ENTRY_POINT_LABELS[raw] ?? 'личный кабинет';
}

function hydrateSettingsFromStore() {
  const p = showcase.profile;
  if (!p) {
    settingsForm.display_name = auth.user?.display_name ?? '';
    return;
  }
  settingsForm.slug = p.slug;
  settingsForm.display_name = p.display_name;
  settingsForm.specialty = p.specialty;
  settingsForm.bio = p.bio;
  settingsForm.city = p.city;
  settingsForm.is_indexed = p.is_indexed;
  settingsForm.is_published = p.is_published;
  settingsForm.payment_sbp_phone = p.payment_sbp_phone ?? '';
  settingsForm.payment_card_hint = p.payment_card_hint ?? '';
  settingsForm.payment_note = p.payment_note;
  settingsForm.kopek_hint_enabled = p.kopek_hint_enabled;
  settingsForm.pickup_enabled = p.pickup_enabled;
  settingsForm.pickup_address = p.pickup_address;
  settingsForm.pickup_schedule = p.pickup_schedule;
  settingsForm.pickup_contact = p.pickup_contact;
  settingsForm.delivery_cdek_enabled = p.delivery_cdek_enabled;
  settingsForm.delivery_post_enabled = p.delivery_post_enabled;
  settingsForm.bonus_enabled = p.bonus_enabled;
  settingsForm.bonus_welcome_points = p.bonus_welcome_points;
  settingsForm.bonus_percent = p.bonus_percent;
  settingsForm.bonus_max_redeem_percent = p.bonus_max_redeem_percent;
  settingsForm.require_client_email = p.require_client_email;
}

async function handleSaveMasterSettings() {
  pageError.value = '';
  pageSuccess.value = '';
  savingSettings.value = true;
  try {
    await showcase.upsertProfile({
      slug: settingsForm.slug,
      display_name: settingsForm.display_name,
      specialty: settingsForm.specialty,
      bio: settingsForm.bio,
      city: settingsForm.city,
      avatar_url: showcase.profile?.avatar_url ?? null,
      is_indexed: settingsForm.is_indexed,
      is_published: settingsForm.is_published,
      payment_sbp_phone: settingsForm.payment_sbp_phone || null,
      payment_card_hint: settingsForm.payment_card_hint || null,
      payment_qr_url: showcase.profile?.payment_qr_url ?? null,
      payment_link: showcase.profile?.payment_link ?? null,
      payment_note: settingsForm.payment_note,
      kopek_hint_enabled: settingsForm.kopek_hint_enabled,
      pickup_enabled: settingsForm.pickup_enabled,
      pickup_address: settingsForm.pickup_address,
      pickup_schedule: settingsForm.pickup_schedule,
      pickup_contact: settingsForm.pickup_contact,
      delivery_cdek_enabled: settingsForm.delivery_cdek_enabled,
      delivery_post_enabled: settingsForm.delivery_post_enabled,
      bonus_enabled: settingsForm.bonus_enabled,
      bonus_welcome_points: Number(settingsForm.bonus_welcome_points) || 0,
      bonus_percent: Number(settingsForm.bonus_percent) || 0,
      bonus_max_redeem_percent: Number(settingsForm.bonus_max_redeem_percent) || 0,
      require_client_email: settingsForm.require_client_email,
    });
    pageSuccess.value = 'Настройки витрины сохранены';
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось сохранить настройки';
  } finally {
    savingSettings.value = false;
  }
}

async function toggleMarketingConsent() {
  pageError.value = '';
  try {
    await auth.updateConsent('marketing_announcements', !marketingGranted.value);
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось обновить согласие';
  }
}

async function handleEmailStep() {
  emailMessage.value = '';
  try {
    if (emailStep.value === 'request') {
      const res = await auth.sendOtp(newEmail.value, 'verify_email');
      emailStep.value = 'confirm';
      emailMessage.value = res.sandbox_code
        ? `Код отправлен (тест: ${res.sandbox_code})`
        : 'Одноразовый код отправлен на указанную почту';
    } else {
      await auth.confirmEmail(newEmail.value, confirmCode.value);
      await messagingStore.loadChannels();
      emailStep.value = 'request';
      confirmCode.value = '';
      emailMessage.value = 'Электронная почта подтверждена';
    }
  } catch (err) {
    emailMessage.value = err instanceof ApiClientError ? err.message : 'Ошибка подтверждения почты';
  }
}

function openTokenSheet() {
  tokenFormError.value = '';
  newlyIssuedToken.value = '';
  tokenForm.name = '';
  tokenForm.scopes = ['showcase:read', 'orders:read', 'crm:read'];
  tokenSheetOpen.value = true;
}

async function handleIssueToken() {
  tokenFormError.value = '';
  issuingToken.value = true;
  try {
    const res = await operatorStore.issueToken({
      name: tokenForm.name,
      scopes: [...tokenForm.scopes],
    });
    newlyIssuedToken.value = res.raw_token;
    tokenCopied.value = false;
    tokenSheetOpen.value = false;
    pageSuccess.value = 'API-токен выпущен';
  } catch (err) {
    tokenFormError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось выпустить API-токен';
  } finally {
    issuingToken.value = false;
  }
}

async function copyIssuedToken() {
  if (!newlyIssuedToken.value) return;
  try {
    await navigator.clipboard.writeText(newlyIssuedToken.value);
    tokenCopied.value = true;
  } catch {
    tokenCopied.value = false;
  }
}

async function handleRevokeToken(id: string) {
  pageError.value = '';
  pageSuccess.value = '';
  try {
    await operatorStore.revokeToken(id);
    pageSuccess.value = 'API-токен отозван';
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось отозвать токен';
  }
}

async function handleSelfDeleteAccount() {
  pageError.value = '';
  deletingAccount.value = true;
  try {
    await selfDeleteAccount();
    realtimeStore.disconnect();
    auth.user = null;
    auth.consents = [];
    showcase.reset();
    qrStore.reset();
    ordersStore.reset();
    crmStore.reset();
    messagingStore.reset();
    operatorStore.reset();
    socialStore.reset();
    deleteAccountOpen.value = false;
    await router.push('/');
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось удалить аккаунт';
  } finally {
    deletingAccount.value = false;
  }
}

async function handleLogout() {
  try {
    realtimeStore.disconnect();
    await auth.logout();
  } finally {
    showcase.reset();
    qrStore.reset();
    ordersStore.reset();
    crmStore.reset();
    messagingStore.reset();
    operatorStore.reset();
    socialStore.reset();
    await router.push('/');
  }
}

onMounted(async () => {
  if (!auth.initialized) {
    const ok = await auth.loadSession();
    if (!ok) {
      await router.replace('/');
      return;
    }
  }
  if (auth.user) {
    await Promise.all([
      showcase.loadMasterWorkspace(),
      messagingStore.loadChannels().catch(() => undefined),
    ]);
    hydrateSettingsFromStore();
    if (showcase.profile) {
      await operatorStore.loadTokens().catch(() => undefined);
    }
  }
});
</script>

<style scoped>
.settings-stack {
  max-width: 820px;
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

.nowrap {
  white-space: nowrap;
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
  flex-direction: column;
  gap: 2px;
  font-size: 14px;
}

@media (min-width: 480px) {
  .meta-row {
    flex-direction: row;
    justify-content: space-between;
    gap: 12px;
  }
}

.meta-row dt {
  color: var(--ink-3);
}

.meta-row dd {
  font-weight: 600;
  color: var(--ink);
  overflow-wrap: anywhere;
}

.account-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.mode-link {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 600;
  text-decoration: none;
}

.form-grid {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.two-cols {
  display: grid;
  grid-template-columns: 1fr;
  gap: 12px;
}

.three-cols {
  display: grid;
  grid-template-columns: 1fr;
  gap: 12px;
}

@media (min-width: 560px) {
  .two-cols {
    grid-template-columns: 1fr 1fr;
  }
  .three-cols {
    grid-template-columns: repeat(3, 1fr);
  }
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
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface-muted);
  color: var(--ink);
  font-size: 14.5px;
}

.textarea {
  padding: 10px 14px;
  resize: vertical;
}

.group-divider {
  font-family: var(--font-display);
  font-size: 14px;
  font-weight: 700;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.toggle-grid {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.check-row {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 44px;
  cursor: pointer;
}

.check-input {
  width: 20px;
  height: 20px;
  accent-color: var(--jade);
  flex-shrink: 0;
}

.check-text {
  font-size: 13.5px;
  color: var(--ink-2);
  line-height: 1.4;
}

.form-actions {
  display: flex;
  justify-content: flex-end;
  padding-top: 6px;
}

.consent-toggle-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  padding: 12px 14px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
}

.ct-copy {
  min-width: 0;
  flex: 1;
}

.ct-title {
  font-weight: 600;
  font-size: 14px;
}

.ct-desc {
  font-size: 12.5px;
  color: var(--ink-3);
}

.switch-btn {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  min-height: 44px;
  padding: 0 10px;
  border-radius: var(--r-s);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 600;
  flex-shrink: 0;
}

.switch-track {
  width: 40px;
  height: 24px;
  border-radius: var(--r-pill);
  background: var(--ink-3);
  padding: 3px;
  display: inline-flex;
  align-items: center;
}

.switch-btn.is-on .switch-track {
  background: var(--jade);
  justify-content: flex-end;
}

.switch-thumb {
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: var(--surface);
}

.switch-btn.is-on .switch-thumb {
  background: var(--on-jade);
}

.consent-log {
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.consent-item {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
  padding: 12px 0;
  border-top: 1px solid var(--border);
  font-size: 13.5px;
}

@media (min-width: 480px) {
  .consent-item {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
}

.ci-meta {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.ci-sub {
  font-size: 12px;
  color: var(--ink-3);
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

.feedback {
  font-size: 13px;
  color: var(--ink-2);
}

.feedback.is-error {
  padding: 10px 12px;
  border-radius: var(--r-s);
  background: var(--danger-tint);
  color: var(--danger);
}

.feedback.is-ok {
  padding: 10px 12px;
  border-radius: var(--r-s);
  background: var(--jade-tint);
  color: var(--jade-ink);
  font-weight: 600;
}

.export-row {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}

.export-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  min-height: 44px;
  padding: 0 16px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface-muted);
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 600;
  text-decoration: none;
}

.export-btn.is-primary {
  background: var(--primary);
  border-color: var(--primary);
  color: var(--on-primary);
}

.channel-list {
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.channel-row {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px 14px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

@media (min-width: 560px) {
  .channel-row {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
  }
}

.ch-copy {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
  flex: 1;
}

.ch-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.ch-name {
  font-size: 14px;
  font-weight: 600;
  color: var(--ink);
}

.ch-desc {
  font-size: 12.5px;
  color: var(--ink-3);
  line-height: 1.4;
}

.channel-row :deep(.status-badge.tone-neutral) {
  background: var(--surface);
  border: 1px solid var(--border-strong);
}

.ch-actions {
  display: flex;
  align-items: center;
  flex-shrink: 0;
}

.ch-actions .switch-btn,
.consent-toggle-row .switch-btn {
  padding-right: 0;
}

.ch-actions .switch-btn {
  padding-left: 0;
}

@media (min-width: 560px) {
  .ch-actions .switch-btn,
  .consent-toggle-row .switch-btn {
    padding-left: 10px;
    padding-right: 0;
  }
}

.section-row-head {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 10px;
}

@media (min-width: 560px) {
  .section-row-head {
    flex-direction: row;
    align-items: flex-start;
    justify-content: space-between;
  }
}

.token-list {
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.token-row {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px 14px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.token-row :deep(.status-badge.tone-neutral) {
  background: var(--surface);
  border: 1px solid var(--border-strong);
}

@media (min-width: 560px) {
  .token-row {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.token-prefix {
  font-size: 12.5px;
  color: var(--ink-3);
}

.token-reveal-box {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px 14px;
  border-radius: var(--r-m);
  background: var(--jade-tint);
  border: 1px solid var(--jade);
}

.token-reveal-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 13px;
  color: var(--jade-ink);
}

.token-code {
  display: block;
  padding: 8px 10px;
  border-radius: var(--r-s);
  background: var(--surface);
  color: var(--ink);
  font-size: 12.5px;
  overflow-wrap: anywhere;
}

.scope-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 2px;
}

@media (min-width: 480px) {
  .scope-grid {
    grid-template-columns: 1fr 1fr;
  }
}

.danger-actions {
  display: flex;
  align-items: center;
}

.ch-action-note {
  font-size: 12.5px;
  color: var(--ink-3);
}

.bind-sheet {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.bind-link-box {
  padding: 12px 14px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
  border: 1px solid var(--border-strong);
  overflow-wrap: anywhere;
}

.bind-link-text {
  font-size: 13px;
  color: var(--ink);
}

.bind-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
</style>
