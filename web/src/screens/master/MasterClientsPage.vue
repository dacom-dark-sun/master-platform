<template>
  <AppShell title="Клиенты" mode="master">
    <header class="page-header">
      <div class="ph-copy">
        <h1 class="page-title">Клиенты</h1>
        <p class="page-sub">
          Ваша изолированная клиентская база с&nbsp;бессрочной меткой источника QR, заметками и&nbsp;локальным бонусным балансом.
        </p>
      </div>
      <div class="ph-actions">
        <BaseButton
          variant="primary"
          size="md"
          data-testid="add-client-btn"
          @click="openAddSheet"
        >
          <AppIcon name="plus" :size="16" />
          Добавить
        </BaseButton>
      </div>
    </header>

    <p v-if="pageError" class="feedback is-error" role="alert">{{ pageError }}</p>

    <div v-if="!showcase.loaded || (crm.loading && !crm.loaded)" class="card">
      Загружаем клиентскую базу...
    </div>

    <section v-else-if="!showcase.profile" class="card empty-card">
      <h2 class="empty-title">Сначала создайте витрину</h2>
      <p class="empty-desc">
        Карточки клиентов создаются автоматически при заказах с&nbsp;вашей витрины или добавляются вручную.
      </p>
      <RouterLink to="/app/master/showcase" class="primary-link">Создать витрину</RouterLink>
    </section>

    <template v-else>
      <!-- Поиск и фильтр по метке QR -->
      <div class="search-toolbar">
        <div class="search-wrap">
          <AppIcon name="search" :size="16" class="search-ico" />
          <input
            v-model.trim="searchText"
            type="search"
            placeholder="Имя, почта, телефон или заметка"
            class="search-input"
            aria-label="Поиск клиентов"
            @keyup.enter="applySearch"
          />
        </div>
        <div class="search-sub-row">
          <div class="select-wrap">
            <select
              v-model="selectedQrId"
              class="filter-select"
              aria-label="Фильтр по QR-источнику"
              @change="applySearch"
            >
              <option value="">Все источники</option>
              <option v-for="qr in qrStore.qrCodes" :key="qr.id" :value="qr.id">
                {{ qr.label }}
              </option>
            </select>
            <svg
              class="select-chevron"
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="m6 9 6 6 6-6" />
            </svg>
          </div>
          <BaseButton variant="primary" size="sm" @click="applySearch">Найти</BaseButton>
        </div>
      </div>

      <!-- Пустое состояние -->
      <section v-if="crm.clients.length === 0" class="card empty-card">
        <div class="empty-icon">
          <AppIcon name="users" :size="24" />
        </div>
        <h2 class="empty-title">Клиентов пока нет</h2>
        <p class="empty-desc">
          Добавьте первого клиента вручную кнопкой «Добавить» или поделитесь ссылкой на&nbsp;витрину. Экспорт всей базы доступен в&nbsp;разделе «Профиль и настройки».
        </p>
      </section>

      <!-- Сетка карточек клиентов -->
      <section v-else class="clients-grid">
        <article
          v-for="client in crm.clients"
          :key="client.id"
          class="client-card"
          :data-testid="`client-card-${client.id}`"
        >
          <div class="client-head">
            <div class="client-ident">
              <span class="client-avatar" aria-hidden="true">{{ initialsOf(client.display_name) }}</span>
              <div class="client-copy">
                <h2 class="client-name">{{ client.display_name }}</h2>
                <p v-if="client.email || client.phone" class="client-contact num">
                  <span>{{ client.email }}</span>
                  <span v-if="client.email && client.phone"> · </span>
                  <span>{{ client.phone }}</span>
                </p>
              </div>
            </div>
            <StatusBadge v-if="client.source_label" tone="jade" shape="dot">
              {{ client.source_label }}
            </StatusBadge>
          </div>

          <!-- Ровная 3-колоночная строка метрик (tabular-nums) -->
          <div class="client-metrics">
            <div class="metric-cell">
              <span class="metric-lbl">Бонусный баланс</span>
              <span class="metric-val display-num is-jade">{{ client.bonus_balance }}&nbsp;б.</span>
            </div>
            <div class="metric-cell">
              <span class="metric-lbl">Заказы</span>
              <span class="metric-val display-num">{{ client.orders_count }}</span>
            </div>
            <div class="metric-cell">
              <span class="metric-lbl">Сумма</span>
              <span class="metric-val display-num">{{ formatExactKopeks(client.total_spent_kopeks) }}</span>
            </div>
          </div>

          <p v-if="client.notes" class="client-notes">{{ client.notes }}</p>

          <div class="client-footer">
            <span class="client-since num">
              В базе с&nbsp;{{ formatShortDate(client.created_at) }}
            </span>
            <BaseButton
              variant="secondary"
              size="sm"
              data-testid="open-client-btn"
              @click="openDetailSheet(client)"
            >
              Карточка и баллы
            </BaseButton>
          </div>
        </article>
      </section>

      <div v-if="crm.nextCursor" class="load-more-wrap">
        <BaseButton
          variant="secondary"
          size="md"
          :disabled="crm.loading"
          @click="crm.loadMasterClients({ q: searchText, sourceQrId: selectedQrId || undefined, append: true })"
        >
          Показать ещё клиентов
        </BaseButton>
      </div>
    </template>

    <!-- Шторка добавления клиента -->
    <BottomSheet :open="addOpen" title="Добавить клиента" @close="addOpen = false">
      <form class="form-grid" @submit.prevent="handleAddClient">
        <label class="field">
          <span class="field-label">Имя клиента</span>
          <input
            v-model.trim="addForm.display_name"
            data-testid="client-name-input"
            type="text"
            required
            minlength="2"
            maxlength="80"
            placeholder="Мария Ковалёва"
            class="input"
          />
        </label>

        <div class="two-cols">
          <label class="field">
            <span class="field-label">Электронная почта (для автосклейки)</span>
            <input
              v-model.trim="addForm.email"
              data-testid="client-email-input"
              type="email"
              maxlength="160"
              placeholder="client@example.ru"
              class="input"
            />
          </label>
          <label class="field">
            <span class="field-label">Телефон</span>
            <input
              v-model.trim="addForm.phone"
              data-testid="client-phone-input"
              type="tel"
              maxlength="32"
              placeholder="+7 999 123-45-67"
              class="input num"
            />
          </label>
        </div>

        <label v-if="qrStore.qrCodes.length > 0" class="field">
          <span class="field-label">Метка источника QR (необязательно)</span>
          <div class="select-wrap">
            <select v-model="addForm.source_qr_id" class="filter-select">
              <option value="">Без метки QR</option>
              <option v-for="qr in qrStore.qrCodes" :key="qr.id" :value="qr.id">
                {{ qr.label }}
              </option>
            </select>
            <svg
              class="select-chevron"
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="m6 9 6 6 6-6" />
            </svg>
          </div>
        </label>

        <label class="field">
          <span class="field-label">Заметки мастера</span>
          <textarea
            v-model.trim="addForm.notes"
            data-testid="client-notes-input"
            rows="3"
            maxlength="2000"
            placeholder="Предпочтения, размеры, история знакомства"
            class="textarea"
          ></textarea>
        </label>

        <p v-if="formError" class="feedback is-error" role="alert">{{ formError }}</p>

        <div class="sheet-actions">
          <BaseButton variant="secondary" size="md" type="button" @click="addOpen = false">
            Отмена
          </BaseButton>
          <BaseButton
            variant="primary"
            size="md"
            type="submit"
            :disabled="saving"
            data-testid="client-save-btn"
          >
            {{ saving ? 'Сохраняем...' : 'Сохранить' }}
          </BaseButton>
        </div>
      </form>
    </BottomSheet>

    <!-- Шторка карточки клиента: заметки + бонусные баллы мастера -->
    <BottomSheet
      :open="activeClient !== null"
      :title="activeClient?.display_name ?? 'Клиент'"
      @close="activeClient = null"
    >
      <template v-if="activeClient">
        <form class="form-grid" @submit.prevent="handleUpdateClient">
          <div class="two-cols">
            <label class="field">
              <span class="field-label">Имя</span>
              <input v-model.trim="editForm.display_name" type="text" required class="input" />
            </label>
            <label class="field">
              <span class="field-label">Телефон</span>
              <input v-model.trim="editForm.phone" type="tel" class="input num" />
            </label>
          </div>

          <label class="field">
            <span class="field-label">Заметки мастера</span>
            <textarea v-model.trim="editForm.notes" rows="2" maxlength="2000" class="textarea"></textarea>
          </label>

          <div class="sheet-actions">
            <BaseButton variant="primary" size="sm" type="submit" :disabled="saving">
              Сохранить карточку
            </BaseButton>
          </div>
        </form>

        <div class="bonus-panel">
          <div class="bp-head">
            <span class="bp-title">Бонусный баланс мастера</span>
            <span class="bp-balance display-num">{{ activeClient.bonus_balance }}&nbsp;б.</span>
          </div>

          <form class="bonus-form" @submit.prevent="handleAdjustBonus">
            <div class="two-cols">
              <label class="field">
                <span class="field-label">Баллы (+ начислить / − списать)</span>
                <input
                  v-model.number="bonusForm.delta_points"
                  data-testid="bonus-delta-input"
                  type="number"
                  required
                  class="input num"
                />
              </label>
              <label class="field">
                <span class="field-label">Причина</span>
                <input
                  v-model.trim="bonusForm.reason"
                  data-testid="bonus-reason-input"
                  type="text"
                  required
                  maxlength="200"
                  placeholder="Подарок за отзыв"
                  class="input"
                />
              </label>
            </div>
            <BaseButton
              variant="jade"
              size="sm"
              type="submit"
              :disabled="savingBonus"
              data-testid="bonus-submit-btn"
            >
              {{ savingBonus ? 'Проводим...' : 'Провести операцию с баллами' }}
            </BaseButton>
          </form>

          <div v-if="crm.ledgerEntries.length > 0" class="ledger-list">
            <div v-for="entry in crm.ledgerEntries" :key="entry.id" class="ledger-row">
              <div class="ledger-copy">
                <span class="ledger-reason">{{ entry.reason }}</span>
                <span class="ledger-date num">{{ formatShortDate(entry.created_at) }}</span>
              </div>
              <span
                class="ledger-delta num"
                :class="entry.delta_points > 0 ? 'is-pos' : 'is-neg'"
              >
                {{ entry.delta_points > 0 ? `+${entry.delta_points}` : entry.delta_points }}&nbsp;б.
              </span>
            </div>
          </div>
        </div>

        <p v-if="detailError" class="feedback is-error" role="alert">{{ detailError }}</p>
      </template>
    </BottomSheet>
  </AppShell>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, reactive, ref } from 'vue';
import { RouterLink } from 'vue-router';
import { ApiClientError, type MasterClientDto } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';
import { useCrmStore } from '../../stores/crmStore';
import { formatExactKopeks } from '../../stores/ordersStore';
import { useQrStore } from '../../stores/qrStore';
import { useRealtimeStore } from '../../stores/realtimeStore';
import { useShowcaseStore } from '../../stores/showcaseStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import AppShell from '../../ui/components/AppShell.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import BottomSheet from '../../ui/components/BottomSheet.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';

const auth = useAuthStore();
const showcase = useShowcaseStore();
const qrStore = useQrStore();
const crm = useCrmStore();
const realtime = useRealtimeStore();

const pageError = ref('');
const formError = ref('');
const detailError = ref('');
const searchText = ref('');
const selectedQrId = ref('');
const addOpen = ref(false);
const saving = ref(false);
const savingBonus = ref(false);
const activeClient = ref<MasterClientDto | null>(null);
const bonusIdemKey = ref('');

const addForm = reactive({
  display_name: '',
  email: '',
  phone: '',
  source_qr_id: '',
  notes: '',
});

const editForm = reactive({
  display_name: '',
  phone: '',
  notes: '',
});

const bonusForm = reactive({
  delta_points: 100,
  reason: '',
});

let unsubscribeSse: (() => void) | null = null;

function nextIdemKey(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return `bon-${crypto.randomUUID()}`;
  }
  return `bon-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
}

function initialsOf(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length >= 2) return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  return name.slice(0, 2).toUpperCase() || 'КЛ';
}

function formatShortDate(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '';
  return d.toLocaleDateString('ru-RU', { day: '2-digit', month: 'short', year: 'numeric' });
}

function openAddSheet() {
  formError.value = '';
  addForm.display_name = '';
  addForm.email = '';
  addForm.phone = '';
  addForm.source_qr_id = '';
  addForm.notes = '';
  addOpen.value = true;
}

async function openDetailSheet(client: MasterClientDto) {
  detailError.value = '';
  activeClient.value = client;
  editForm.display_name = client.display_name;
  editForm.phone = client.phone ?? '';
  editForm.notes = client.notes;
  bonusForm.delta_points = 100;
  bonusForm.reason = '';
  bonusIdemKey.value = nextIdemKey();
  try {
    await crm.loadBonusLedger(client.id);
  } catch (err) {
    detailError.value = err instanceof ApiClientError ? err.message : 'Не удалось загрузить историю баллов';
  }
}

async function applySearch() {
  pageError.value = '';
  try {
    await crm.loadMasterClients({
      q: searchText.value,
      sourceQrId: selectedQrId.value || undefined,
      append: false,
    });
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось загрузить клиентов';
  }
}

async function handleAddClient() {
  formError.value = '';
  saving.value = true;
  try {
    await crm.addClient({
      display_name: addForm.display_name,
      email: addForm.email || null,
      phone: addForm.phone || null,
      source_qr_id: addForm.source_qr_id || null,
      notes: addForm.notes,
    });
    addOpen.value = false;
  } catch (err) {
    formError.value = err instanceof ApiClientError ? err.message : 'Не удалось добавить клиента';
  } finally {
    saving.value = false;
  }
}

async function handleUpdateClient() {
  if (!activeClient.value) return;
  detailError.value = '';
  saving.value = true;
  try {
    const updated = await crm.saveClient(activeClient.value.id, {
      display_name: editForm.display_name,
      phone: editForm.phone || null,
      notes: editForm.notes,
    });
    activeClient.value = updated;
  } catch (err) {
    detailError.value = err instanceof ApiClientError ? err.message : 'Не удалось обновить карточку';
  } finally {
    saving.value = false;
  }
}

async function handleAdjustBonus() {
  if (!activeClient.value) return;
  detailError.value = '';
  savingBonus.value = true;
  try {
    if (!bonusIdemKey.value) bonusIdemKey.value = nextIdemKey();
    const entry = await crm.submitBonusAdjust(
      activeClient.value.id,
      {
        delta_points: Number(bonusForm.delta_points),
        reason: bonusForm.reason,
      },
      bonusIdemKey.value
    );
    activeClient.value = { ...activeClient.value, bonus_balance: entry.balance_after };
    bonusForm.reason = '';
    bonusIdemKey.value = nextIdemKey();
  } catch (err) {
    detailError.value = err instanceof ApiClientError ? err.message : 'Не удалось провести операцию';
  } finally {
    savingBonus.value = false;
  }
}

onMounted(async () => {
  pageError.value = '';
  try {
    if (!auth.initialized) await auth.loadSession();
    if (auth.user) {
      if (!showcase.loaded) await showcase.loadMasterWorkspace();
      if (showcase.profile) {
        await Promise.all([
          crm.loadMasterClients({ append: false }),
          qrStore.loaded ? Promise.resolve() : qrStore.loadQrCodes(),
        ]);
      }
      unsubscribeSse = realtime.subscribe((ev) => {
        if ((ev.type.startsWith('order.') || ev.type === 'bonus.updated') && showcase.profile) {
          void crm.loadMasterClients({
            q: searchText.value,
            sourceQrId: selectedQrId.value || undefined,
            append: false,
          });
        }
      });
    }
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось загрузить клиентов';
  }
});

onUnmounted(() => {
  if (unsubscribeSse) {
    unsubscribeSse();
    unsubscribeSse = null;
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

.search-toolbar {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.search-sub-row {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 8px;
  align-items: center;
}

@media (min-width: 680px) {
  .search-toolbar {
    flex-direction: row;
    align-items: center;
  }
  .search-sub-row {
    display: flex;
    align-items: center;
    flex-shrink: 0;
  }
}

.search-wrap {
  position: relative;
  flex: 1;
  display: flex;
  align-items: center;
}

.search-ico {
  position: absolute;
  left: 12px;
  color: var(--ink-3);
  pointer-events: none;
}

.select-wrap {
  position: relative;
  display: flex;
  align-items: center;
  width: 100%;
}

.select-chevron {
  position: absolute;
  right: 12px;
  color: var(--ink-2);
  pointer-events: none;
}

.search-input,
.filter-select {
  min-height: 44px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface-muted);
  color: var(--ink);
  font-size: 14px;
}

.search-input {
  width: 100%;
  padding: 0 14px 0 36px;
}

.filter-select {
  width: 100%;
  appearance: none;
  -webkit-appearance: none;
  padding: 0 36px 0 14px;
  cursor: pointer;
}

.card,
.client-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 18px;
  box-shadow: var(--shadow-card);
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

.clients-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 14px;
}

@media (min-width: 760px) {
  .clients-grid {
    grid-template-columns: repeat(2, 1fr);
  }
}

.client-card {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.client-head {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

@media (min-width: 520px) {
  .client-head {
    flex-direction: row;
    align-items: flex-start;
    justify-content: space-between;
  }
}

.client-ident {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.client-avatar {
  width: 42px;
  height: 42px;
  border-radius: var(--r-pill);
  background: var(--surface-muted);
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 14px;
  font-weight: 700;
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.client-copy {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.client-name {
  font-family: var(--font-display);
  font-size: 16.5px;
  font-weight: 700;
  line-height: 1.25;
}

.client-contact {
  font-size: 12.5px;
  color: var(--ink-3);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.client-metrics {
  display: grid;
  grid-template-columns: minmax(0, 1.35fr) minmax(0, 0.7fr) minmax(0, 0.95fr);
  gap: 10px;
  padding: 12px 14px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.metric-cell {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 4px;
}

.metric-lbl {
  font-size: 12px;
  color: var(--ink-3);
}

.metric-val {
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 700;
  color: var(--ink);
}

.metric-val.is-jade {
  color: var(--jade-ink);
}

.client-notes {
  font-size: 13.5px;
  color: var(--ink-2);
  line-height: 1.45;
}

.client-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin-top: auto;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.client-since {
  font-size: 12px;
  color: var(--ink-3);
}

.load-more-wrap {
  display: flex;
  justify-content: center;
}

.form-grid {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.two-cols {
  display: grid;
  grid-template-columns: 1fr;
  gap: 12px;
}

@media (min-width: 520px) {
  .two-cols {
    grid-template-columns: 1fr 1fr;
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

.input,
.textarea {
  width: 100%;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface-muted);
  color: var(--ink);
  font-size: 14.5px;
}

.input {
  min-height: 44px;
  padding: 0 14px;
}

.textarea {
  padding: 12px 14px;
  resize: vertical;
}

.sheet-actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}

.bonus-panel {
  margin-top: 16px;
  padding: 16px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.bp-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 10px;
}

.bp-title {
  font-family: var(--font-display);
  font-size: 15px;
  font-weight: 700;
}

.bp-balance {
  font-size: 20px;
  font-weight: 700;
  color: var(--jade-ink);
}

.bonus-form {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.ledger-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.ledger-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  font-size: 13px;
}

.ledger-copy {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.ledger-reason {
  color: var(--ink);
  font-weight: 500;
}

.ledger-date {
  font-size: 11.5px;
  color: var(--ink-3);
}

.ledger-delta {
  font-weight: 700;
  white-space: nowrap;
}

.ledger-delta.is-pos {
  color: var(--jade-ink);
}

.ledger-delta.is-neg {
  color: var(--danger);
}

.feedback {
  font-size: 13px;
  font-weight: 600;
  padding: 10px 14px;
  border-radius: var(--r-s);
}

.feedback.is-error {
  background: var(--danger-tint);
  color: var(--danger);
}
</style>
