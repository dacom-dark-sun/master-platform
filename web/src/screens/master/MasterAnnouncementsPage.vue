<template>
  <AppShell title="Анонсы" mode="master">
    <header class="page-header">
      <div class="ph-copy">
        <h1 class="page-title">Анонсы</h1>
        <p class="page-sub">
          Короткие новости по вашей базе клиентов или по отдельной метке QR-кода. В каждое сообщение добавляется ссылка отписки в один клик.
        </p>
      </div>
      <div class="ph-actions">
        <BaseButton
          variant="primary"
          size="md"
          :disabled="!showcase.profile || store.quota.remaining_this_week <= 0"
          data-testid="create-announcement-btn"
          @click="openCreateSheet"
        >
          <AppIcon name="send" :size="16" />
          Новый анонс
        </BaseButton>
      </div>
    </header>

    <p v-if="pageError" class="feedback is-error" role="alert">{{ pageError }}</p>
    <p v-if="pageSuccess" class="feedback is-ok" role="status">{{ pageSuccess }}</p>

    <div v-if="store.loading && !store.masterLoaded" class="card">Загружаем историю анонсов...</div>

    <section v-else-if="!showcase.profile" class="card empty-card">
      <h2 class="empty-title">Сначала создайте витрину</h2>
      <p class="empty-desc">
        Анонсы отправляются клиентам вашей мастерской. Создайте профиль витрины, чтобы начать собирать базу.
      </p>
      <RouterLink to="/app/master/showcase" class="primary-link">Создать витрину</RouterLink>
    </section>

    <template v-else>
      <!-- Антиспам-квота на текущую неделю -->
      <section class="card quota-card">
        <div class="quota-copy">
          <span class="quota-label">Недельный лимит защиты от спама</span>
          <span class="quota-value num">
            Использовано {{ store.quota.used_this_week }} из {{ store.quota.weekly_limit }} на этой неделе
          </span>
        </div>
        <StatusBadge
          :tone="store.quota.remaining_this_week > 0 ? 'jade' : 'warn'"
          :shape="store.quota.remaining_this_week > 0 ? 'check' : 'dot'"
        >
          {{
            store.quota.remaining_this_week > 0
              ? `Осталось ${store.quota.remaining_this_week}`
              : 'Лимит исчерпан'
          }}
        </StatusBadge>
      </section>

      <section v-if="store.masterAnnouncements.length === 0" class="card empty-card">
        <div class="empty-icon">
          <AppIcon name="bell" :size="24" />
        </div>
        <h2 class="empty-title">Анонсов пока нет</h2>
        <p class="empty-desc">
          Сообщите постоянным клиентам о свежем обжиге, свободных местах на мастер-класс или участии в выставке.
        </p>
        <BaseButton
          variant="primary"
          size="md"
          :disabled="store.quota.remaining_this_week <= 0"
          @click="openCreateSheet"
        >
          <AppIcon name="send" :size="16" />
          Написать первый анонс
        </BaseButton>
      </section>

      <section v-else class="ann-list">
        <article
          v-for="ann in store.masterAnnouncements"
          :key="ann.id"
          class="card ann-card"
        >
          <div class="ann-head">
            <div class="ann-title-wrap">
              <h2 class="ann-title">{{ ann.title }}</h2>
              <span class="ann-date num">{{ formatDate(ann.created_at) }}</span>
            </div>
            <StatusBadge
              :tone="ann.target_qr_label ? 'jade' : 'neutral'"
              :shape="ann.target_qr_label ? 'dot' : 'ring'"
            >
              {{ ann.target_qr_label ?? 'Вся база клиентов' }}
            </StatusBadge>
          </div>

          <p class="ann-body">{{ ann.body }}</p>

          <div class="ann-metrics">
            <div class="metric-cell">
              <span class="metric-lbl">Получатели с согласием</span>
              <span class="metric-val num">{{ ann.recipients_count }}</span>
            </div>
            <div class="metric-cell">
              <span class="metric-lbl">Доставлено</span>
              <span class="metric-val is-jade num">{{ ann.delivered_count }}</span>
            </div>
          </div>
        </article>

        <div v-if="store.masterNextCursor" class="load-more-row">
          <BaseButton
            variant="secondary"
            size="md"
            :disabled="store.loading"
            @click="store.loadMasterAnnouncements(true)"
          >
            {{ store.loading ? 'Загружаем...' : 'Показать ещё' }}
          </BaseButton>
        </div>
      </section>
    </template>

    <!-- Шторка создания нового анонса -->
    <BottomSheet :open="createOpen" title="Новый анонс клиентам" @close="createOpen = false">
      <form class="form-grid" @submit.prevent="handlePublish">
        <label class="field">
          <span class="field-label">Заголовок анонса</span>
          <input
            v-model.trim="form.title"
            data-testid="announcement-title-input"
            type="text"
            minlength="3"
            maxlength="120"
            required
            placeholder="Свежий обжиг: кружки и чайники"
            class="input"
          />
        </label>

        <label class="field">
          <span class="field-label">Сегмент получателей</span>
          <select
            v-model="form.target_qr_id"
            data-testid="announcement-segment-select"
            class="input select-input"
          >
            <option value="">Все клиенты мастерской</option>
            <option v-for="qr in qrStore.qrCodes" :key="qr.id" :value="qr.id">
              Метка QR: {{ qr.label }}
            </option>
          </select>
        </label>

        <label class="field">
          <span class="field-label">Текст сообщения</span>
          <textarea
            v-model.trim="form.body"
            data-testid="announcement-body-input"
            rows="4"
            minlength="5"
            maxlength="2000"
            required
            placeholder="В субботу с 12:00 откроем новую серию работ в мастерской и на витрине."
            class="input textarea"
          ></textarea>
          <span class="field-hint">
            Анонс получат клиенты с активным согласием на рассылку. Ссылка отписки в один клик добавляется автоматически.
          </span>
        </label>

        <p v-if="formError" class="feedback is-error" role="alert">{{ formError }}</p>

        <div class="sheet-actions">
          <BaseButton variant="secondary" size="md" type="button" @click="createOpen = false">
            Отмена
          </BaseButton>
          <BaseButton
            variant="primary"
            size="md"
            type="submit"
            :disabled="submitting"
            data-testid="announcement-submit-btn"
          >
            {{ submitting ? 'Отправляем...' : 'Отправить анонс' }}
          </BaseButton>
        </div>
      </form>
    </BottomSheet>
  </AppShell>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue';
import { RouterLink } from 'vue-router';
import { ApiClientError } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';
import { useMessagingStore } from '../../stores/messagingStore';
import { useQrStore } from '../../stores/qrStore';
import { useShowcaseStore } from '../../stores/showcaseStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import AppShell from '../../ui/components/AppShell.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import BottomSheet from '../../ui/components/BottomSheet.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';

const auth = useAuthStore();
const showcase = useShowcaseStore();
const qrStore = useQrStore();
const store = useMessagingStore();

const createOpen = ref(false);
const submitting = ref(false);
const pageError = ref('');
const pageSuccess = ref('');
const formError = ref('');
const submitKey = ref('');

const form = reactive({
  title: '',
  body: '',
  target_qr_id: '',
});

const dateFormatter = new Intl.DateTimeFormat('ru-RU', {
  dateStyle: 'medium',
  timeStyle: 'short',
});

function formatDate(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : dateFormatter.format(d);
}

function generateIdempotencyKey(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return `ann-${crypto.randomUUID()}`;
  }
  return `ann-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
}

function openCreateSheet() {
  formError.value = '';
  form.title = '';
  form.body = '';
  form.target_qr_id = '';
  submitKey.value = generateIdempotencyKey();
  createOpen.value = true;
}

async function handlePublish() {
  formError.value = '';
  pageSuccess.value = '';
  submitting.value = true;
  try {
    await store.publishAnnouncement(
      {
        title: form.title,
        body: form.body,
        target_qr_id: form.target_qr_id || null,
        idempotency_key: submitKey.value,
      },
      submitKey.value
    );
    createOpen.value = false;
    pageSuccess.value = 'Анонс поставлен в очередь доставки';
  } catch (err) {
    formError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось отправить анонс';
  } finally {
    submitting.value = false;
  }
}

onMounted(async () => {
  pageError.value = '';
  try {
    if (!auth.initialized) {
      await auth.loadSession();
    }
    if (auth.user) {
      if (!showcase.loaded) {
        await showcase.loadMasterWorkspace();
      }
      if (showcase.profile) {
        await Promise.all([
          store.loadMasterAnnouncements(false),
          qrStore.loaded ? Promise.resolve() : qrStore.loadQrCodes(),
        ]);
      }
    }
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось загрузить анонсы';
  }
});
</script>

<style scoped>
.page-header {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

@media (min-width: 720px) {
  .page-header {
    flex-direction: row;
    align-items: flex-end;
    justify-content: space-between;
  }
}

.ph-copy {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.page-title {
  font-family: var(--font-display);
  font-size: 24px;
  font-weight: 700;
  letter-spacing: -0.025em;
}

.page-sub {
  font-size: 14px;
  color: var(--ink-2);
  line-height: 1.5;
  max-width: 58ch;
}

.card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 18px;
  box-shadow: var(--shadow-card);
}

.quota-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

@media (min-width: 520px) {
  .quota-card {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.quota-copy {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.quota-label {
  font-size: 12.5px;
  color: var(--ink-3);
}

.quota-value {
  font-size: 14.5px;
  font-weight: 600;
  color: var(--ink);
}

.empty-card {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 12px;
  padding: 28px 24px;
}

.empty-icon {
  width: 48px;
  height: 48px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
  color: var(--ink-2);
  display: grid;
  place-items: center;
}

.empty-title {
  font-family: var(--font-display);
  font-size: 18px;
  font-weight: 700;
}

.empty-desc {
  font-size: 14px;
  color: var(--ink-2);
  max-width: 52ch;
}

.primary-link {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0 16px;
  border-radius: var(--r-s);
  background: var(--primary);
  color: var(--on-primary);
  font-size: 14px;
  font-weight: 600;
  text-decoration: none;
}

.ann-list {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.ann-card {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.ann-head {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
}

@media (min-width: 560px) {
  .ann-head {
    flex-direction: row;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }
}

.ann-title-wrap {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.ann-title {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  line-height: 1.3;
  overflow-wrap: anywhere;
}

.ann-date {
  font-size: 12.5px;
  color: var(--ink-3);
}

.ann-body {
  font-size: 14.5px;
  color: var(--ink-2);
  line-height: 1.55;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.ann-metrics {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
  padding: 10px 12px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.metric-cell {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 4px;
  min-width: 0;
}

.metric-lbl {
  font-size: 12px;
  color: var(--ink-3);
}

.metric-val {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  color: var(--ink);
}

.metric-val.is-jade {
  color: var(--jade-ink);
}

.load-more-row {
  display: flex;
  justify-content: center;
}

.form-grid {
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

.field-hint {
  font-size: 12px;
  color: var(--ink-3);
  line-height: 1.45;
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

.select-input {
  appearance: none;
  padding-right: 36px;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='16' height='16' viewBox='0 0 24 24' fill='none' stroke='%2364748b' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m6 9 6 6 6-6'/%3E%3C/svg%3E");
  background-repeat: no-repeat;
  background-position: right 12px center;
}

.textarea {
  padding: 10px 14px;
  resize: vertical;
}

.sheet-actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  padding-top: 4px;
}

.feedback {
  font-size: 13px;
  padding: 10px 12px;
  border-radius: var(--r-s);
}

.feedback.is-error {
  background: var(--danger-tint);
  color: var(--danger);
}

.feedback.is-ok {
  background: var(--jade-tint);
  color: var(--jade-ink);
  font-weight: 600;
}
</style>
