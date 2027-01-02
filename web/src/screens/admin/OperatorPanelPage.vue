<template>
  <AppShell title="Панель оператора" mobile-title="Оператор" mode="master">
    <div v-if="!auth.initialized" class="card">Проверяем права доступа...</div>

    <section v-else-if="auth.user?.role !== 'operator'" class="card empty-card">
      <div class="empty-icon">
        <AppIcon name="shield" :size="24" />
      </div>
      <h1 class="empty-title">Доступ ограничен</h1>
      <p class="empty-desc">
        Этот раздел предназначен только для оператора платформы (модерация жалоб, контроль очереди и&nbsp;исполнение запросов 152&#8209;ФЗ&nbsp;РФ).
      </p>
      <RouterLink to="/app/profile" class="primary-link">Вернуться в профиль</RouterLink>
    </section>

    <div v-else class="admin-stack">
      <header class="page-header">
        <div class="ph-copy">
          <h1 class="page-title">Панель оператора</h1>
          <p class="page-sub">
            Модерация жалоб, ограничение спам-рассылок, обезличивание ПДн по&nbsp;152&#8209;ФЗ&nbsp;РФ и&nbsp;контроль фоновой очереди доставки.
          </p>
        </div>
        <BaseButton variant="secondary" size="md" :disabled="store.loadingAdmin" @click="refreshAll">
          <AppIcon name="repeat" :size="15" />
          Обновить
        </BaseButton>
      </header>

      <p v-if="pageError" class="feedback is-error" role="alert">{{ pageError }}</p>
      <p v-if="pageSuccess" class="feedback is-ok" role="status">{{ pageSuccess }}</p>

      <!-- 1. Состояние очереди jobs (без ПДн) -->
      <section class="card">
        <div class="section-head">
          <h2 class="section-title">Очередь фоновой доставки (jobs)</h2>
          <p class="section-sub">Сводка по статусам задач доставки без персональных данных.</p>
        </div>

        <div class="jobs-grid">
          <div class="job-cell">
            <span class="job-lbl">В очереди</span>
            <span class="job-val num">{{ store.jobsHealth?.pending ?? 0 }}</span>
          </div>
          <div class="job-cell">
            <span class="job-lbl">В работе</span>
            <span class="job-val num">{{ store.jobsHealth?.processing ?? 0 }}</span>
          </div>
          <div class="job-cell">
            <span class="job-lbl">Выполнено</span>
            <span class="job-val is-jade num">{{ store.jobsHealth?.done ?? 0 }}</span>
          </div>
          <div class="job-cell">
            <span class="job-lbl">Ошибки</span>
            <span
              class="job-val num"
              :class="{ 'is-danger': (store.jobsHealth?.failed ?? 0) > 0 }"
            >
              {{ store.jobsHealth?.failed ?? 0 }}
            </span>
          </div>
        </div>
      </section>

      <!-- 2. Жалобы и модерация -->
      <section class="card" data-testid="operator-reports-card">
        <div class="section-row">
          <div class="section-head">
            <h2 class="section-title">Жалобы на витрины и рассылки</h2>
            <p class="section-sub">
              Каждое решение фиксируется в неизменяемом журнале аудита.
            </p>
          </div>
          <div class="filter-chips" role="tablist" aria-label="Фильтр жалоб">
            <button
              v-for="tab in reportTabs"
              :key="tab.value"
              type="button"
              role="tab"
              :aria-selected="store.reportsFilter === tab.value"
              class="chip-btn"
              :class="{ 'is-active': store.reportsFilter === tab.value }"
              @click="store.loadReports(tab.value, false)"
            >
              {{ tab.label }}
            </button>
          </div>
        </div>

        <p v-if="store.reports.length === 0" class="muted-note">
          В выбранной категории жалоб нет.
        </p>

        <div v-else class="report-list">
          <article
            v-for="rep in store.reports"
            :key="rep.id"
            class="report-item"
            :data-testid="`abuse-report-${rep.id}`"
          >
            <div class="report-head">
              <div class="report-meta">
                <span class="report-master">{{ rep.target_master_name }}</span>
                <span class="report-slug num">/@{{ rep.target_master_slug }}</span>
              </div>
              <div class="report-badges">
                <StatusBadge tone="warn" shape="dot">{{ reasonLabel(rep.reason) }}</StatusBadge>
                <StatusBadge
                  :tone="rep.status === 'open' ? 'warn' : rep.status === 'resolved' ? 'jade' : 'neutral'"
                  :shape="rep.status === 'resolved' ? 'check' : 'ring'"
                >
                  {{ statusLabel(rep.status) }}
                </StatusBadge>
              </div>
            </div>

            <p class="report-details">{{ rep.details }}</p>
            <p class="report-date num">{{ formatDate(rep.created_at) }}</p>

            <p v-if="rep.resolution_note" class="report-resolution">
              Решение: {{ rep.resolution_note }}
            </p>

            <div v-if="rep.status === 'open'" class="report-actions">
              <BaseButton
                variant="primary"
                size="sm"
                data-testid="resolve-block-broadcasts-btn"
                @click="handleResolve(rep.id, 'resolved', false, true, 'Ограничены рассылки')"
              >
                Ограничить анонсы
              </BaseButton>
              <BaseButton
                variant="secondary"
                size="sm"
                @click="handleResolve(rep.id, 'resolved', true, true, 'Витрина скрыта оператором')"
              >
                Скрыть витрину
              </BaseButton>
              <BaseButton
                variant="secondary"
                size="sm"
                @click="handleResolve(rep.id, 'dismissed', false, false, 'Нарушений не выявлено')"
              >
                Отклонить
              </BaseButton>
            </div>
          </article>
        </div>

        <div v-if="store.reportsNextCursor" class="load-more-row">
          <BaseButton variant="secondary" size="sm" @click="store.loadReports(store.reportsFilter, true)">
            Показать ещё
          </BaseButton>
        </div>
      </section>

      <!-- 3. Исполнение запроса субъекта ПДн (152-ФЗ РФ) -->
      <section class="card" data-testid="operator-pdn-card">
        <div class="section-head">
          <h2 class="section-title">Удаление и обезличивание ПДн <span class="nowrap">(152&#8209;ФЗ&nbsp;РФ)</span></h2>
          <p class="section-sub">
            Транзакционно отзывает сессии и API-токены, удаляет каналы уведомлений и обезличивает ПДн в CRM и заказах с сохранением финансовой статистики мастеров.
          </p>
        </div>

        <form class="pdn-form" @submit.prevent="handleAnonymizeUser">
          <input
            v-model.trim="targetUserId"
            data-testid="anonymize-user-id-input"
            type="text"
            required
            aria-label="UUID пользователя для обезличивания ПДн"
            placeholder="UUID пользователя (например, 019c...)"
            class="input num"
          />
          <BaseButton
            variant="danger"
            size="md"
            type="submit"
            :disabled="anonymizing"
            data-testid="anonymize-submit-btn"
          >
            {{ anonymizing ? 'Выполняем...' : 'Обезличить ПДн' }}
          </BaseButton>
        </form>
      </section>

      <!-- 4. Неизменяемый журнал аудита -->
      <section class="card" data-testid="operator-audit-card">
        <div class="section-head">
          <h2 class="section-title">Журнал аудита операций</h2>
          <p class="section-sub">Фиксирует действия оператора, выпуск и отзыв API-токенов и запросы ИИ-агентов без ПДн.</p>
        </div>

        <p v-if="store.auditLog.length === 0" class="muted-note">Записей аудита пока нет.</p>

        <ul v-else class="audit-list">
          <li v-for="entry in store.auditLog" :key="entry.id" class="audit-row">
            <div class="audit-copy">
              <span class="audit-action num">{{ entry.action }}</span>
              <span class="audit-meta num">
                {{ entry.target_type }} · {{ formatDate(entry.created_at) }}
              </span>
            </div>
            <StatusBadge
              :tone="entry.outcome === 'success' ? 'jade' : 'warn'"
              :shape="entry.outcome === 'success' ? 'check' : 'dot'"
            >
              {{ entry.outcome === 'success' ? 'Успешно' : entry.outcome }}
            </StatusBadge>
          </li>
        </ul>

        <div v-if="store.auditNextCursor" class="load-more-row">
          <BaseButton variant="secondary" size="sm" @click="store.loadAuditLog(true)">
            Показать ещё
          </BaseButton>
        </div>
      </section>
    </div>
  </AppShell>
</template>

<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { RouterLink, useRouter } from 'vue-router';
import { ApiClientError } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';
import { useOperatorStore } from '../../stores/operatorStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import AppShell from '../../ui/components/AppShell.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';

const router = useRouter();
const auth = useAuthStore();
const store = useOperatorStore();

const pageError = ref('');
const pageSuccess = ref('');
const targetUserId = ref('');
const anonymizing = ref(false);

const reportTabs = [
  { value: 'open', label: 'Открытые' },
  { value: 'all', label: 'Все' },
  { value: 'resolved', label: 'Решённые' },
  { value: 'dismissed', label: 'Отклонённые' },
];

const REASON_LABELS: Record<string, string> = {
  spam: 'Спам-рассылка',
  fraud: 'Мошенничество',
  inappropriate: 'Неприемлемый контент',
  pdn_violation: 'Нарушение 152-ФЗ',
  other: 'Другое',
};

const STATUS_LABELS: Record<string, string> = {
  open: 'Открыта',
  resolved: 'Решена',
  dismissed: 'Отклонена',
};

const dateFormatter = new Intl.DateTimeFormat('ru-RU', {
  dateStyle: 'medium',
  timeStyle: 'short',
});

function formatDate(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : dateFormatter.format(d);
}

function reasonLabel(raw: string): string {
  return REASON_LABELS[raw] ?? raw;
}

function statusLabel(raw: string): string {
  return STATUS_LABELS[raw] ?? raw;
}

async function refreshAll() {
  pageError.value = '';
  try {
    await store.loadAdminOverview();
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось загрузить данные оператора';
  }
}

async function handleResolve(
  id: string,
  status: 'resolved' | 'dismissed',
  blockStorefront: boolean,
  blockBroadcasts: boolean,
  resolutionNote: string
) {
  pageError.value = '';
  pageSuccess.value = '';
  try {
    await store.resolveReport(id, {
      status,
      resolution_note: resolutionNote,
      block_storefront: blockStorefront,
      block_broadcasts: blockBroadcasts,
    });
    pageSuccess.value = 'Решение по жалобе сохранено в журнале аудита';
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось обработать жалобу';
  }
}

async function handleAnonymizeUser() {
  pageError.value = '';
  pageSuccess.value = '';
  anonymizing.value = true;
  try {
    const res = await store.anonymizeUser(targetUserId.value);
    targetUserId.value = '';
    pageSuccess.value = `ПДн обезличены: карточек CRM ${res.anonymized_clients_count}, заказов ${res.anonymized_orders_count}, сессий отозвано ${res.revoked_sessions_count}`;
  } catch (err) {
    pageError.value =
      err instanceof ApiClientError ? err.message : 'Не удалось выполнить обезличивание ПДн';
  } finally {
    anonymizing.value = false;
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
  if (auth.user?.role === 'operator') {
    await refreshAll();
  }
});
</script>

<style scoped>
.admin-stack {
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.page-header {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 12px;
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

.page-sub,
.section-sub {
  font-size: 13.5px;
  color: var(--ink-2);
  line-height: 1.5;
  max-width: 62ch;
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

.section-head {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.section-row {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

@media (min-width: 720px) {
  .section-row {
    flex-direction: row;
    align-items: flex-start;
    justify-content: space-between;
  }
}

.section-title {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
}

.nowrap {
  white-space: nowrap;
}

.jobs-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

@media (min-width: 560px) {
  .jobs-grid {
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }
}

.job-cell {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 4px;
  padding: 12px 14px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.job-lbl {
  font-size: 12px;
  color: var(--ink-3);
}

.job-val {
  font-family: var(--font-display);
  font-size: 20px;
  font-weight: 700;
  color: var(--ink);
}

.job-val.is-jade {
  color: var(--jade-ink);
}

.job-val.is-danger {
  color: var(--danger);
}

.filter-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.chip-btn {
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-pill);
  border: 1px solid var(--border-strong);
  background: var(--surface);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 600;
}

.chip-btn.is-active {
  background: var(--primary);
  border-color: var(--primary);
  color: var(--on-primary);
}

.report-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.report-item {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 14px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.report-item :deep(.status-badge.tone-neutral) {
  background: var(--surface);
  border: 1px solid var(--border-strong);
}

.report-head {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
}

@media (min-width: 560px) {
  .report-head {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.report-meta {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 8px;
}

.report-master {
  font-family: var(--font-display);
  font-size: 15.5px;
  font-weight: 700;
}

.report-slug,
.report-date {
  font-size: 12.5px;
  color: var(--ink-3);
}

.report-badges {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.report-details {
  font-size: 14px;
  color: var(--ink-2);
  line-height: 1.5;
  overflow-wrap: anywhere;
}

.report-resolution {
  font-size: 13px;
  color: var(--jade-ink);
  font-weight: 600;
}

.report-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  padding-top: 6px;
}

.pdn-form {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

@media (min-width: 600px) {
  .pdn-form {
    flex-direction: row;
    align-items: center;
  }
}

.input {
  width: 100%;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface-muted);
  color: var(--ink);
  font-size: 14px;
}

.audit-list {
  list-style: none;
  display: flex;
  flex-direction: column;
}

.audit-row {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
  padding: 12px 0;
  border-top: 1px solid var(--border);
}

@media (min-width: 520px) {
  .audit-row {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.audit-copy {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.audit-action {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--ink);
  overflow-wrap: anywhere;
}

.audit-meta {
  font-size: 12px;
  color: var(--ink-3);
}

.muted-note {
  font-size: 13.5px;
  color: var(--ink-3);
}

.load-more-row {
  display: flex;
  justify-content: center;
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
  font-size: 20px;
  font-weight: 700;
}

.empty-desc {
  font-size: 14px;
  color: var(--ink-2);
  line-height: 1.5;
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
