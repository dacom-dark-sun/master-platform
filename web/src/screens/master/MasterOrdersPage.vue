<template>
  <AppShell title="Заказы" mode="master">
    <header class="page-header">
      <div class="ph-copy">
        <div class="title-row">
          <h1 class="page-title">Заказы</h1>
          <span v-if="realtime.connected" class="live-pill">
            <span class="live-dot" aria-hidden="true"></span>
            В реальном времени
          </span>
        </div>
        <p class="page-sub">
          Управляйте заявками, подтверждайте прямые оплаты и&nbsp;оповещайте клиентов о&nbsp;готовности или отправке.
        </p>
      </div>
    </header>

    <p v-if="pageError" class="feedback is-error" role="alert">{{ pageError }}</p>

    <div v-if="!showcase.loaded || (orders.masterLoading && !orders.masterLoaded)" class="card">
      Загружаем заказы...
    </div>

    <section v-else-if="!showcase.profile" class="card empty-card">
      <h2 class="empty-title">Сначала создайте витрину</h2>
      <p class="empty-desc">
        Заявки поступают с&nbsp;вашей личной витрины `/@slug`. Настройте профиль мастера за&nbsp;3&nbsp;минуты.
      </p>
      <RouterLink to="/app/master/showcase" class="primary-link">Создать витрину</RouterLink>
    </section>

    <template v-else>
      <!-- Компактная обсидиановая карточка активного QR-события (QrPassCard из DESIGN.md) -->
      <section v-if="qrStore.pinnedQr" class="qr-pass-compact">
        <div class="pass-info">
          <span class="pass-badge">
            <span class="pulse-dot" aria-hidden="true"></span>
            Активный QR-код
          </span>
          <span class="pass-name">{{ qrStore.pinnedQr.label }}</span>
        </div>
        <div class="pass-right">
          <span class="pass-metric num">
            {{ qrStore.pinnedQr.scans_count }}&nbsp;перех. · {{ qrStore.pinnedQr.orders_count }}&nbsp;зак.
          </span>
          <RouterLink to="/app/master/qr" class="pass-open-btn">
            <AppIcon name="qr" :size="16" />
            Открыть QR
          </RouterLink>
        </div>
      </section>

      <!-- Поиск и фильтр по статусу оплаты (FR28) -->
      <div class="search-toolbar">
        <div class="search-wrap">
          <AppIcon name="search" :size="16" class="search-ico" />
          <input
            v-model.trim="searchText"
            type="search"
            placeholder="Поиск по номеру, изделию или клиенту"
            class="search-input"
            aria-label="Поиск заказов"
            @keyup.enter="applySearch"
          />
        </div>
        <div class="search-sub-row">
          <div class="select-wrap">
            <select
              v-model="paymentFilter"
              class="filter-select"
              aria-label="Фильтр по оплате"
              @change="applySearch"
            >
              <option value="all">Любая оплата</option>
              <option value="unpaid">Не оплачен</option>
              <option value="partial">Частичная оплата</option>
              <option value="paid">Оплачен полностью</option>
              <option value="not_required">Без оплаты</option>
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

      <!-- Фильтры по статусам (min-height 44px) -->
      <div class="filter-chips" role="tablist" aria-label="Фильтр заказов">
        <button
          v-for="tab in STATUS_TABS"
          :key="tab.code"
          type="button"
          role="tab"
          :aria-selected="orders.activeStatusFilter === tab.code"
          class="chip"
          :class="{ 'is-active': orders.activeStatusFilter === tab.code }"
          @click="selectFilter(tab.code)"
        >
          {{ tab.label }}
        </button>
      </div>

      <!-- Пустое состояние -->
      <section v-if="orders.masterOrders.length === 0" class="card empty-card">
        <div class="empty-icon">
          <AppIcon name="orders" :size="24" />
        </div>
        <h2 class="empty-title">Заказов пока нет</h2>
        <p class="empty-desc">
          Поделитесь ссылкой на&nbsp;витрину `/@{{ showcase.profile.slug }}` или покажите QR-код на&nbsp;ярмарке. Новые заявки отображаются в&nbsp;этом списке без перезагрузки экрана.
        </p>
        <RouterLink to="/app/master/qr" class="primary-link">Перейти к QR-кодам</RouterLink>
      </section>

      <!-- Список заказов мастера -->
      <section v-else class="orders-list">
        <article
          v-for="order in orders.masterOrders"
          :key="order.id"
          class="order-card"
          :data-testid="`master-order-${order.order_number}`"
        >
          <div class="order-head">
            <div class="order-head-main">
              <div class="order-meta-top">
                <span class="order-num num">{{ order.order_number }}</span>
                <span class="order-date num">{{ formatDate(order.created_at) }}</span>
                <span v-if="order.source_qr_code" class="qr-tag num">QR: {{ order.source_qr_code }}</span>
              </div>
              <h2 class="order-title">{{ order.item_title }}</h2>
              <p class="order-client">Клиент: {{ order.client_display_name }}</p>
            </div>
            <div class="order-badges">
              <StatusBadge
                :tone="orderStatusMeta(order.status, order.item_kind).tone"
                :shape="orderStatusMeta(order.status, order.item_kind).shape"
              >
                {{ orderStatusMeta(order.status, order.item_kind).label }}
              </StatusBadge>
              <StatusBadge v-if="order.client_marked_paid" tone="warn" shape="dot">
                Клиент отметил оплату
              </StatusBadge>
            </div>
          </div>

          <OrderStepper :item-kind="order.item_kind" :status="order.status" />

          <!-- Тональная сводка оплаты и получения (без вложенной карточки) -->
          <div class="order-details">
            <div class="finance-grid">
              <div class="fin-cell">
                <span class="fin-lbl">Сумма заказа</span>
                <span class="fin-val display-num">{{ formatExactKopeks(order.total_kopeks) }}</span>
              </div>
              <div class="fin-cell">
                <span class="fin-lbl">Оплачено</span>
                <span class="fin-val num is-jade">{{ formatExactKopeks(order.paid_kopeks) }}</span>
              </div>
              <div class="fin-cell">
                <span class="fin-lbl">Остаток</span>
                <span class="fin-val num">{{ formatExactKopeks(order.remaining_kopeks) }}</span>
              </div>
            </div>

            <div v-if="order.remaining_kopeks > 0 && order.kopek_hint > 0" class="kopek-line num">
              Подсказка сверки СБП: <strong>{{ formatExactKopeks(suggestedTransferKopeks(order)) }}</strong>
            </div>

            <div class="delivery-line">
              <strong>Получение:</strong> {{ deliveryMethodLabel(order.delivery_method) }}
              <template v-if="order.delivery_method !== 'pickup' && order.delivery_address">
                · {{ order.delivery_address }}
              </template>
              <template v-else-if="order.pickup_note">
                · {{ order.pickup_note }}
              </template>
            </div>

            <div v-if="order.delivery_tracking_number" class="tracking-line num">
              <strong>Трек-номер:</strong> {{ order.delivery_tracking_number }}
            </div>

            <div v-if="order.handover_note" class="note-line">
              <strong>Передача:</strong> {{ order.handover_note }}
            </div>

            <div v-if="order.client_comment" class="note-line">
              <strong>Комментарий клиента:</strong> {{ order.client_comment }}
            </div>

            <div v-if="order.reference_photos.length > 0" class="ref-photos">
              <a
                v-for="url in order.reference_photos"
                :key="url"
                :href="url"
                target="_blank"
                rel="noopener noreferrer"
                class="ref-thumb"
              >
                <img :src="url" alt="Фото-референс к заявке" />
              </a>
            </div>

            <div v-if="order.payment_receipt_url" class="note-line">
              <strong>Чек клиента:</strong>
              <a
                :href="order.payment_receipt_url"
                target="_blank"
                rel="noopener noreferrer"
                class="receipt-link"
              >
                Открыть файл
              </a>
            </div>
          </div>

          <!-- Конкретные кнопки действий по текущему статусу -->
          <div
            v-if="order.status !== 'cancelled' && (order.status !== 'completed' || order.remaining_kopeks > 0)"
            class="order-actions"
          >
            <div class="actions-primary">
              <BaseButton
                v-if="order.remaining_kopeks > 0"
                variant="jade"
                size="sm"
                :disabled="busyId === order.id"
                data-testid="confirm-payment-btn"
                @click="handleConfirmPayment(order)"
              >
                {{
                  order.paid_kopeks < order.prepay_kopeks
                    ? `Подтвердить предоплату (${formatExactKopeks(order.prepay_kopeks - order.paid_kopeks)})`
                    : `Подтвердить доплату (${formatExactKopeks(order.remaining_kopeks)})`
                }}
              </BaseButton>

              <BaseButton
                v-if="canStartWork(order)"
                variant="primary"
                size="sm"
                :disabled="busyId === order.id"
                data-testid="start-work-btn"
                @click="handleStartWork(order)"
              >
                {{ order.item_kind === 'service' ? 'Подтвердить запись' : 'Взять в работу' }}
              </BaseButton>

              <BaseButton
                v-if="canNotifyHandover(order)"
                variant="primary"
                size="sm"
                :disabled="busyId === order.id"
                data-testid="handover-btn"
                @click="openHandoverSheet(order)"
              >
                Готов — оповестить клиента
              </BaseButton>

              <BaseButton
                v-if="canComplete(order)"
                variant="jade"
                size="sm"
                :disabled="busyId === order.id"
                data-testid="complete-order-btn"
                @click="handleComplete(order)"
              >
                {{ order.item_kind === 'service' ? 'Отметить проведённым' : 'Завершить (выдан)' }}
              </BaseButton>
            </div>

            <button
              v-if="order.status !== 'completed'"
              type="button"
              class="text-btn is-danger"
              :disabled="busyId === order.id"
              @click="handleCancel(order)"
            >
              Отменить
            </button>
          </div>
        </article>
      </section>

      <div v-if="orders.masterNextCursor" class="load-more-wrap">
        <BaseButton
          variant="secondary"
          size="md"
          :disabled="orders.masterLoading"
          @click="orders.loadMasterOrders(orders.activeStatusFilter, true)"
        >
          Показать ещё заказы
        </BaseButton>
      </div>
    </template>

    <!-- Шторка «Готов — оповестить клиента» (самовывоз или трек-номер СДЭК/Почты) -->
    <BottomSheet
      :open="handoverOrder !== null"
      title="Оповестить клиента о готовности"
      @close="handoverOrder = null"
    >
      <form v-if="handoverOrder" class="form-grid" @submit.prevent="submitHandover">
        <p class="sheet-lead">
          Заказ <strong>{{ handoverOrder.order_number }}</strong> — {{ handoverOrder.item_title }}.
        </p>

        <label v-if="handoverOrder.delivery_method !== 'pickup'" class="field">
          <span class="field-label">
            Трек-номер {{ handoverOrder.delivery_method === 'cdek' ? 'СДЭК' : 'Почты России' }}
          </span>
          <input
            v-model.trim="handoverForm.tracking_number"
            data-testid="handover-tracking-input"
            type="text"
            required
            minlength="4"
            maxlength="80"
            placeholder="Например, CDEK-149283746"
            class="input num"
          />
          <span class="field-hint">
            Доставка оплачивается клиентом отдельно при получении.
          </span>
        </label>

        <label class="field">
          <span class="field-label">
            {{ handoverOrder.delivery_method === 'pickup' ? 'Уточнение для самовывоза' : 'Комментарий к отправлению' }}
          </span>
          <textarea
            v-model.trim="handoverForm.handover_note"
            data-testid="handover-note-input"
            rows="3"
            maxlength="500"
            :placeholder="
              handoverOrder.delivery_method === 'pickup'
                ? 'Изделие готово, можно забрать по адресу мастерской в рабочие часы'
                : 'Упаковано и передано в пункт приёма'
            "
            class="textarea"
          ></textarea>
        </label>

        <p v-if="sheetError" class="feedback is-error" role="alert">{{ sheetError }}</p>

        <div class="sheet-actions">
          <BaseButton variant="secondary" size="md" type="button" @click="handoverOrder = null">
            Отмена
          </BaseButton>
          <BaseButton
            variant="jade"
            size="md"
            type="submit"
            :disabled="busyId === handoverOrder.id"
            data-testid="handover-submit-btn"
          >
            Отправить оповещение
          </BaseButton>
        </div>
      </form>
    </BottomSheet>
  </AppShell>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, reactive, ref } from 'vue';
import { RouterLink } from 'vue-router';
import { ApiClientError, type OrderDto } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';
import {
  deliveryMethodLabel,
  formatExactKopeks,
  orderStatusMeta,
  suggestedTransferKopeks,
  useOrdersStore,
} from '../../stores/ordersStore';
import { useQrStore } from '../../stores/qrStore';
import { useRealtimeStore } from '../../stores/realtimeStore';
import { useShowcaseStore } from '../../stores/showcaseStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import AppShell from '../../ui/components/AppShell.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import BottomSheet from '../../ui/components/BottomSheet.vue';
import OrderStepper from '../../ui/components/OrderStepper.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';

const STATUS_TABS = [
  { code: 'all', label: 'Все' },
  { code: 'awaiting_payment', label: 'Ожидают оплаты' },
  { code: 'in_progress', label: 'В работе' },
  { code: 'ready_handover', label: 'К передаче' },
  { code: 'completed', label: 'Завершённые' },
];

const auth = useAuthStore();
const showcase = useShowcaseStore();
const qrStore = useQrStore();
const orders = useOrdersStore();
const realtime = useRealtimeStore();

const pageError = ref('');
const sheetError = ref('');
const busyId = ref<string | null>(null);
const searchText = ref('');
const paymentFilter = ref('all');
const handoverOrder = ref<OrderDto | null>(null);
const handoverForm = reactive({
  tracking_number: '',
  handover_note: '',
});

let unsubscribeSse: (() => void) | null = null;

function formatDate(iso: string): string {
  const dt = new Date(iso);
  if (Number.isNaN(dt.getTime())) return '';
  return dt.toLocaleDateString('ru-RU', { day: '2-digit', month: 'short', hour: '2-digit', minute: '2-digit' });
}

function canStartWork(order: OrderDto): boolean {
  if (order.item_kind === 'service') {
    return order.status === 'new' && order.prepay_kopeks === 0;
  }
  return order.status === 'paid_prepay' || (order.status === 'new' && order.prepay_kopeks === 0);
}

function canNotifyHandover(order: OrderDto): boolean {
  return order.item_kind === 'item' && order.status === 'in_progress';
}

function canComplete(order: OrderDto): boolean {
  if (order.item_kind === 'service') {
    return order.status === 'confirmed' || (order.status === 'new' && order.prepay_kopeks === 0);
  }
  return order.status === 'ready_handover';
}

async function selectFilter(code: string) {
  pageError.value = '';
  try {
    await orders.loadMasterOrders(code, false, paymentFilter.value, searchText.value);
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось загрузить заказы';
  }
}

async function applySearch() {
  pageError.value = '';
  try {
    await orders.loadMasterOrders(
      orders.activeStatusFilter,
      false,
      paymentFilter.value,
      searchText.value
    );
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось загрузить заказы';
  }
}

async function handleConfirmPayment(order: OrderDto) {
  pageError.value = '';
  busyId.value = order.id;
  try {
    const amountKopeks =
      order.paid_kopeks < order.prepay_kopeks
        ? order.prepay_kopeks - order.paid_kopeks
        : order.remaining_kopeks;
    await orders.masterConfirmPayment(order.id, amountKopeks, order.paid_kopeks);
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось подтвердить оплату';
  } finally {
    busyId.value = null;
  }
}

async function handleStartWork(order: OrderDto) {
  pageError.value = '';
  busyId.value = order.id;
  try {
    await orders.masterStartWork(order.id);
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось обновить статус заказа';
  } finally {
    busyId.value = null;
  }
}

function openHandoverSheet(order: OrderDto) {
  sheetError.value = '';
  handoverOrder.value = order;
  handoverForm.tracking_number = order.delivery_tracking_number || '';
  handoverForm.handover_note =
    order.handover_note ||
    (order.delivery_method === 'pickup' && order.pickup_note ? `Готово к самовывозу: ${order.pickup_note}` : '');
}

async function submitHandover() {
  if (!handoverOrder.value) return;
  sheetError.value = '';
  busyId.value = handoverOrder.value.id;
  try {
    await orders.masterNotifyHandover(handoverOrder.value.id, {
      tracking_number: handoverForm.tracking_number,
      handover_note: handoverForm.handover_note,
    });
    handoverOrder.value = null;
  } catch (err) {
    sheetError.value = err instanceof ApiClientError ? err.message : 'Не удалось оповестить клиента';
  } finally {
    busyId.value = null;
  }
}

async function handleComplete(order: OrderDto) {
  pageError.value = '';
  busyId.value = order.id;
  try {
    await orders.masterComplete(order.id);
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось завершить заказ';
  } finally {
    busyId.value = null;
  }
}

async function handleCancel(order: OrderDto) {
  pageError.value = '';
  busyId.value = order.id;
  try {
    await orders.masterCancel(order.id);
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось отменить заказ';
  } finally {
    busyId.value = null;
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
          orders.loadMasterOrders(orders.activeStatusFilter, false),
          qrStore.loaded ? Promise.resolve() : qrStore.loadQrCodes(),
        ]);
      }
      unsubscribeSse = realtime.subscribe((ev) => {
        if (ev.type.startsWith('order.') && showcase.profile) {
          void orders.loadMasterOrders(orders.activeStatusFilter, false);
        }
      });
    }
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось загрузить заказы';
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
  gap: 10px;
}

.ph-copy {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.title-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
}

.page-title {
  font-family: var(--font-display);
  font-size: 24px;
  font-weight: 700;
  letter-spacing: -0.025em;
}

.live-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 4px 10px;
  border-radius: var(--r-pill);
  background: var(--jade-tint);
  color: var(--jade-ink);
  font-size: 12px;
  font-weight: 600;
}

.live-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--jade);
}

.page-sub {
  font-size: 14px;
  color: var(--ink-2);
  line-height: 1.5;
  max-width: 60ch;
}

.qr-pass-compact {
  background: #0b111a;
  color: #f1f5f9;
  border-radius: var(--r-l);
  padding: 14px 18px;
  border: 1px solid rgba(16, 185, 129, 0.24);
  background-image: radial-gradient(360px 160px at 96% 0%, rgba(16, 185, 129, 0.18), transparent 65%);
  display: flex;
  flex-direction: column;
  gap: 12px;
}

@media (min-width: 640px) {
  .qr-pass-compact {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.pass-info {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.pass-badge {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  font-size: 12px;
  font-weight: 600;
  color: #6ee7b7;
}

.pulse-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #10b981;
}

.pass-name {
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 700;
  color: #ffffff;
}

.pass-right {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
}

.pass-metric {
  font-size: 13px;
  color: #cbd5e1;
  font-weight: 600;
}

.pass-open-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  background: #10b981;
  color: #04130d;
  font-size: 13.5px;
  font-weight: 700;
  text-decoration: none;
  white-space: nowrap;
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

.ref-photos {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  padding-top: 4px;
}

.ref-thumb {
  width: 56px;
  height: 56px;
  border-radius: var(--r-xs);
  overflow: hidden;
  border: 1px solid var(--border);
  display: block;
}

.ref-thumb img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.receipt-link {
  color: var(--jade-ink);
  font-weight: 600;
  text-decoration: underline;
  margin-left: 6px;
}

.filter-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.chip {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-pill);
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 600;
  white-space: nowrap;
}

.chip.is-active {
  background: var(--primary);
  border-color: var(--primary);
  color: var(--on-primary);
}

.card,
.order-card {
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

.orders-list {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.order-card {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.order-head {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

@media (min-width: 680px) {
  .order-head {
    flex-direction: row;
    align-items: flex-start;
    justify-content: space-between;
  }
}

.order-head-main {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.order-meta-top {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: var(--ink-3);
  font-weight: 600;
}

.order-num {
  color: var(--ink-2);
}

.qr-tag {
  padding: 2px 8px;
  border-radius: var(--r-pill);
  background: var(--jade-tint);
  color: var(--jade-ink);
}

.order-title {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  line-height: 1.28;
}

.order-client {
  font-size: 13.5px;
  color: var(--ink-2);
}

.order-badges {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  flex-shrink: 0;
}

.order-details {
  padding: 14px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.finance-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 10px;
}

.fin-cell {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.fin-lbl {
  font-size: 12px;
  color: var(--ink-3);
}

.fin-val {
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 700;
  color: var(--ink);
}

.fin-val.is-jade {
  color: var(--jade-ink);
}

.kopek-line,
.delivery-line,
.tracking-line,
.note-line {
  font-size: 13px;
  color: var(--ink-2);
  line-height: 1.45;
}

.tracking-line {
  color: var(--jade-ink);
}

.order-actions {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 10px;
  padding-top: 12px;
  border-top: 1px solid var(--border);
}

@media (min-width: 600px) {
  .order-actions {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.actions-primary {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

@media (min-width: 600px) {
  .actions-primary {
    flex-direction: row;
    flex-wrap: wrap;
  }
}

.text-btn {
  min-height: 44px;
  padding: 0 10px;
  border-radius: var(--r-s);
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-2);
  align-self: flex-end;
}

.text-btn.is-danger {
  color: var(--danger);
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

.sheet-lead {
  font-size: 14px;
  color: var(--ink-2);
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
  padding-top: 6px;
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
