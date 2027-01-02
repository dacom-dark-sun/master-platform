<template>
  <AppShell title="Анонсы" mode="client">
    <header class="page-header">
      <h1 class="page-title">Анонсы мастеров</h1>
      <p class="page-sub">
        Короткие новости от мастеров, с которыми вы знакомы. Отписаться от любого мастера можно в один клик.
      </p>
    </header>

    <p v-if="pageError" class="feedback is-error" role="alert">{{ pageError }}</p>
    <p v-if="pageSuccess" class="feedback is-ok" role="status">{{ pageSuccess }}</p>

    <section v-if="auth.initialized && !marketingGranted" class="card info-banner">
      <div class="info-copy">
        <h2 class="info-title">Получение анонсов отключено</h2>
        <p class="info-desc">
          В настройках профиля отключено согласие на анонсы мастеров. Вы можете включить его в любой момент.
        </p>
      </div>
      <RouterLink to="/app/profile" class="banner-link">Открыть настройки</RouterLink>
    </section>

    <div v-if="store.loading && !store.clientLoaded" class="card">Загружаем анонсы...</div>

    <section v-else-if="store.clientAnnouncements.length === 0" class="card empty-card">
      <div class="empty-icon">
        <AppIcon name="bell" :size="24" />
      </div>
      <h2 class="empty-title">Новых анонсов пока нет</h2>
      <p class="empty-desc">
        Здесь отображаются сообщения от ваших мастеров о новых изделиях и открытых записях на мастер-классы.
      </p>
      <RouterLink to="/app/client/masters" class="primary-link">Перейти к «Моим мастерам»</RouterLink>
    </section>

    <section v-else class="feed-list">
      <article
        v-for="item in store.clientAnnouncements"
        :key="item.id"
        class="card feed-card"
      >
        <div class="feed-head">
          <RouterLink :to="`/@${item.master_slug}`" class="master-name-link">
            {{ item.master_name }}
          </RouterLink>
          <span class="feed-date num">{{ formatDate(item.created_at) }}</span>
        </div>

        <h2 class="feed-title">{{ item.title }}</h2>
        <p class="feed-body">{{ item.body }}</p>

        <div class="feed-actions">
          <RouterLink :to="`/@${item.master_slug}`" class="store-link">
            Открыть витрину
            <AppIcon name="arrow-right" :size="15" />
          </RouterLink>
          <div class="feed-right-actions">
            <button
              type="button"
              class="unsub-btn"
              data-testid="client-report-btn"
              @click="openReportSheet(item.master_id, item.id, item.master_name)"
            >
              Пожаловаться
            </button>
            <button
              type="button"
              class="unsub-btn"
              data-testid="client-unsubscribe-btn"
              @click="handleUnsubscribe(item.master_id, item.master_name)"
            >
              Отписаться от мастера
            </button>
          </div>
        </div>
      </article>

      <div v-if="store.clientNextCursor" class="load-more-row">
        <BaseButton
          variant="secondary"
          size="md"
          :disabled="store.loading"
          @click="store.loadClientAnnouncements(true)"
        >
          {{ store.loading ? 'Загружаем...' : 'Показать ещё' }}
        </BaseButton>
      </div>
    </section>

    <BottomSheet
      :open="reportTarget !== null"
      title="Пожаловаться оператору"
      @close="reportTarget = null"
    >
      <form v-if="reportTarget" class="report-form" @submit.prevent="handleSubmitReport">
        <p class="page-sub">Мастерская: <strong>{{ reportTarget.masterName }}</strong></p>

        <label class="field">
          <span class="field-label">Причина жалобы</span>
          <select
            v-model="reportForm.reason"
            data-testid="report-reason-select"
            class="input select-input"
          >
            <option value="spam">Спам-рассылка</option>
            <option value="fraud">Мошенничество</option>
            <option value="inappropriate">Неприемлемый контент</option>
            <option value="pdn_violation">Нарушение 152-ФЗ</option>
            <option value="other">Другое</option>
          </select>
        </label>

        <label class="field">
          <span class="field-label">Описание</span>
          <textarea
            v-model.trim="reportForm.details"
            data-testid="report-details-input"
            rows="3"
            minlength="5"
            maxlength="1000"
            required
            placeholder="Кратко опишите нарушение"
            class="input textarea"
          ></textarea>
        </label>

        <p v-if="reportError" class="feedback is-error" role="alert">{{ reportError }}</p>

        <div class="sheet-actions">
          <BaseButton variant="secondary" size="md" type="button" @click="reportTarget = null">
            Отмена
          </BaseButton>
          <BaseButton
            variant="primary"
            size="md"
            type="submit"
            :disabled="sendingReport"
            data-testid="report-submit-btn"
          >
            {{ sendingReport ? 'Отправляем...' : 'Отправить жалобу' }}
          </BaseButton>
        </div>
      </form>
    </BottomSheet>
  </AppShell>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref } from 'vue';
import { RouterLink } from 'vue-router';
import { ApiClientError, createAbuseReport } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';
import { useMessagingStore } from '../../stores/messagingStore';
import { useRealtimeStore } from '../../stores/realtimeStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import AppShell from '../../ui/components/AppShell.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import BottomSheet from '../../ui/components/BottomSheet.vue';

const auth = useAuthStore();
const store = useMessagingStore();
const realtime = useRealtimeStore();

const pageError = ref('');
const pageSuccess = ref('');
const reportTarget = ref<{ masterId: string; announcementId: string; masterName: string } | null>(
  null
);
const reportError = ref('');
const sendingReport = ref(false);
const reportForm = reactive({ reason: 'spam', details: '' });
let stopListening: (() => void) | null = null;

const marketingGranted = computed(() => {
  const latest = auth.consents.find((c) => c.consent_type === 'marketing_announcements');
  return latest ? latest.granted : false;
});

const dateFormatter = new Intl.DateTimeFormat('ru-RU', {
  dateStyle: 'medium',
  timeStyle: 'short',
});

function formatDate(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : dateFormatter.format(d);
}

async function handleUnsubscribe(masterId: string, masterName: string) {
  pageError.value = '';
  pageSuccess.value = '';
  try {
    await store.unsubscribeMaster(masterId);
    pageSuccess.value = `Вы отписались от анонсов «${masterName}»`;
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось выполнить отписку';
  }
}

function openReportSheet(masterId: string, announcementId: string, masterName: string) {
  reportError.value = '';
  reportForm.reason = 'spam';
  reportForm.details = '';
  reportTarget.value = { masterId, announcementId, masterName };
}

async function handleSubmitReport() {
  if (!reportTarget.value) return;
  reportError.value = '';
  sendingReport.value = true;
  try {
    await createAbuseReport({
      target_master_id: reportTarget.value.masterId,
      announcement_id: reportTarget.value.announcementId,
      reason: reportForm.reason,
      details: reportForm.details,
    });
    reportTarget.value = null;
    pageSuccess.value = 'Жалоба отправлена оператору платформы';
  } catch (err) {
    reportError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось отправить жалобу';
  } finally {
    sendingReport.value = false;
  }
}

onMounted(async () => {
  pageError.value = '';
  try {
    if (!auth.initialized) {
      await auth.loadSession();
    }
    if (auth.user) {
      await store.loadClientAnnouncements(false);
      realtime.connect();
      stopListening = realtime.subscribe((ev) => {
        if (ev.type === 'announcement.published') {
          void store.loadClientAnnouncements(false);
        }
      });
    }
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось загрузить анонсы';
  }
});

onUnmounted(() => {
  stopListening?.();
  stopListening = null;
});
</script>

<style scoped>
.page-header {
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

.info-banner {
  display: flex;
  flex-direction: column;
  gap: 12px;
  background: var(--surface-muted);
}

@media (min-width: 560px) {
  .info-banner {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.info-copy {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.info-title {
  font-family: var(--font-display);
  font-size: 15.5px;
  font-weight: 700;
}

.info-desc {
  font-size: 13.5px;
  color: var(--ink-2);
}

.banner-link {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface);
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 600;
  text-decoration: none;
  white-space: nowrap;
}

.empty-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  gap: 12px;
  padding: 40px 24px;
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

.feed-list {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.feed-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.feed-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  column-gap: 8px;
  row-gap: 0;
}

.master-name-link {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  font-size: 14px;
  font-weight: 700;
  color: var(--ink);
  text-decoration: none;
}

.master-name-link:hover {
  text-decoration: underline;
  text-underline-offset: 3px;
}

.feed-date {
  font-size: 12.5px;
  color: var(--ink-3);
}

.feed-title {
  font-family: var(--font-display);
  font-size: 17.5px;
  font-weight: 700;
  line-height: 1.3;
  overflow-wrap: anywhere;
}

.feed-body {
  font-size: 14.5px;
  color: var(--ink-2);
  line-height: 1.55;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.feed-actions {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 8px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.feed-right-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

@media (min-width: 480px) {
  .feed-actions {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
  .feed-right-actions {
    justify-content: flex-end;
  }
  .unsub-btn:last-child {
    margin-right: -12px;
  }
}

.report-form {
  display: flex;
  flex-direction: column;
  gap: 12px;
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
}

.store-link {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 600;
  text-decoration: none;
}

.unsub-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 0 12px;
  border-radius: var(--r-s);
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-3);
}

.unsub-btn:hover {
  color: var(--danger);
  background: var(--danger-tint);
}

.load-more-row {
  display: flex;
  justify-content: center;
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
