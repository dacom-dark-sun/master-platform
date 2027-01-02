<template>
  <AppShell title="Мои заказы" mode="client">
    <header class="page-header">
      <div class="title-row">
        <h1 class="page-title">Мои заказы</h1>
        <span v-if="realtime.connected" class="live-pill">
          <span class="live-dot" aria-hidden="true"></span>
          Обновляется само
        </span>
      </div>
      <p class="page-sub">
        Статусы заявок, реквизиты прямой оплаты мастеру и&nbsp;данные для получения обновляются автоматически.
      </p>
    </header>

    <p v-if="pageError" class="feedback is-error" role="alert">{{ pageError }}</p>

    <div v-if="orders.clientLoading && !orders.clientLoaded" class="card">
      Загружаем ваши заказы...
    </div>

    <section v-else-if="orders.clientOrders.length === 0" class="card empty-card">
      <div class="empty-icon">
        <AppIcon name="orders" :size="24" />
      </div>
      <h2 class="empty-title">У вас пока нет заказов</h2>
      <p class="empty-desc">
        Откройте витрину мастера по&nbsp;его прямой ссылке или QR-коду и&nbsp;выберите изделие или занятие.
      </p>
    </section>

    <section v-else class="orders-list">
      <article
        v-for="order in orders.clientOrders"
        :key="order.id"
        class="order-card"
        :data-testid="`client-order-${order.order_number}`"
      >
        <div class="order-head">
          <div class="order-head-main">
            <div class="order-meta-top">
              <span class="order-num num">{{ order.order_number }}</span>
              <span class="order-date num">{{ formatDate(order.created_at) }}</span>
            </div>
            <h2 class="order-title">{{ order.item_title }}</h2>
            <RouterLink :to="`/@${order.master_slug}`" class="master-link">
              <AppIcon name="store" :size="14" />
              <span>{{ order.master_display_name }}</span>
            </RouterLink>
          </div>

          <StatusBadge
            :tone="orderStatusMeta(order.status, order.item_kind).tone"
            :shape="orderStatusMeta(order.status, order.item_kind).shape"
          >
            {{ orderStatusMeta(order.status, order.item_kind).label }}
          </StatusBadge>
        </div>

        <OrderStepper :item-kind="order.item_kind" :status="order.status" />

        <!-- Блок оплаты и реквизитов мастера -->
        <div class="info-block">
          <div class="finance-row">
            <div class="fin-cell">
              <span class="fin-lbl">Стоимость</span>
              <span class="fin-val display-num">{{ formatExactKopeks(order.total_kopeks) }}</span>
            </div>
            <div class="fin-cell">
              <span class="fin-lbl">Подтверждено</span>
              <span class="fin-val num is-jade">{{ formatExactKopeks(order.paid_kopeks) }}</span>
            </div>
            <div class="fin-cell">
              <span class="fin-lbl">К оплате</span>
              <span class="fin-val num">{{ formatExactKopeks(order.remaining_kopeks) }}</span>
            </div>
          </div>

          <template v-if="order.remaining_kopeks > 0 && order.status !== 'cancelled'">
            <div class="pay-hint">
              <span class="pay-hint-lbl">
                {{ order.paid_kopeks < order.prepay_kopeks ? 'Предоплата к переводу:' : 'Остаток к переводу:' }}
              </span>
              <strong class="pay-amount display-num">
                {{ formatExactKopeks(suggestedTransferKopeks(order)) }}
              </strong>
              <span v-if="order.kopek_hint > 0" class="pay-sub">
                (копейки помогают мастеру быстрее сверить перевод)
              </span>
            </div>

            <div class="requisites">
              <p v-if="order.payment_sbp_phone" class="req-line num">
                <strong>СБП по телефону:</strong> {{ order.payment_sbp_phone }}
              </p>
              <p v-if="order.payment_card_hint" class="req-line num">
                <strong>Карта / счёт:</strong> {{ order.payment_card_hint }}
              </p>
              <p v-if="order.payment_link" class="req-line">
                <strong>Ссылка оплаты:</strong>
                <a :href="order.payment_link" target="_blank" rel="noopener noreferrer" class="ext-link">
                  Открыть реквизиты
                </a>
              </p>
              <div v-if="order.payment_qr_url" class="payment-qr-box">
                <img :src="order.payment_qr_url" alt="QR-код оплаты мастера" class="payment-qr-img" />
              </div>
              <p v-if="order.payment_note" class="req-line">{{ order.payment_note }}</p>
              <p
                v-if="!order.payment_sbp_phone && !order.payment_card_hint && !order.payment_link && !order.payment_qr_url && !order.payment_note"
                class="req-line"
              >
                Оплата напрямую мастеру при подтверждении заказа.
              </p>
            </div>
          </template>
        </div>

        <!-- Блок получения / трек-номера -->
        <div class="info-block">
          <p class="req-line">
            <strong>Получение:</strong> {{ deliveryMethodLabel(order.delivery_method) }}
          </p>
          <p v-if="order.delivery_method === 'pickup' && order.pickup_note" class="req-line">
            <strong>Адрес и график:</strong> {{ order.pickup_note }}
          </p>
          <p v-if="order.delivery_method !== 'pickup' && order.delivery_address" class="req-line">
            <strong>Адрес доставки:</strong> {{ order.delivery_address }}
          </p>
          <button
            v-if="order.delivery_tracking_number"
            type="button"
            class="tracking-btn num"
            @click="copyTracking(order.id, order.delivery_tracking_number)"
          >
            <AppIcon name="copy" :size="15" />
            <span>Трек-номер: {{ order.delivery_tracking_number }}</span>
            <span v-if="copiedTrackingId === order.id" class="copied-hint">Скопировано</span>
          </button>
          <p v-if="order.handover_note" class="req-line">
            <strong>Сообщение мастера:</strong> {{ order.handover_note }}
          </p>
        </div>

        <!-- Действия клиента -->
        <div
          v-if="order.status !== 'cancelled' && (order.status !== 'completed' || order.remaining_kopeks > 0)"
          class="order-actions"
        >
          <div class="actions-left">
            <template v-if="order.remaining_kopeks > 0 && !order.client_marked_paid">
              <BaseButton
                variant="jade"
                size="sm"
                :disabled="busyId === order.id"
                data-testid="client-mark-paid-btn"
                @click="handleMarkPaid(order)"
              >
                Я оплатил
              </BaseButton>
              <label class="receipt-upload-btn">
                <input
                  type="file"
                  accept="image/*"
                  class="sr-only"
                  :disabled="busyId === order.id"
                  @change="handleReceiptUpload(order, $event)"
                />
                <span>{{ receiptUrls[order.id] ? 'Чек прикреплён' : 'Прикрепить чек' }}</span>
              </label>
            </template>
            <StatusBadge v-else-if="order.client_marked_paid" tone="warn" shape="ring">
              Ожидает подтверждения мастера
            </StatusBadge>
          </div>

          <button
            v-if="order.paid_kopeks === 0 && (order.status === 'new' || order.status === 'awaiting_payment')"
            type="button"
            class="text-btn is-danger"
            :disabled="busyId === order.id"
            @click="handleCancel(order)"
          >
            Отменить заявку
          </button>
        </div>
      </article>
    </section>

    <div v-if="orders.clientNextCursor" class="load-more-wrap">
      <BaseButton
        variant="secondary"
        size="md"
        :disabled="orders.clientLoading"
        @click="orders.loadClientOrders(true)"
      >
        Показать ещё заказы
      </BaseButton>
    </div>
  </AppShell>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, reactive, ref } from 'vue';
import { RouterLink } from 'vue-router';
import { ApiClientError, uploadClientOrderMedia, type OrderDto } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';
import {
  deliveryMethodLabel,
  formatExactKopeks,
  orderStatusMeta,
  suggestedTransferKopeks,
  useOrdersStore,
} from '../../stores/ordersStore';
import { useRealtimeStore } from '../../stores/realtimeStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import AppShell from '../../ui/components/AppShell.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import OrderStepper from '../../ui/components/OrderStepper.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';

const auth = useAuthStore();
const orders = useOrdersStore();
const realtime = useRealtimeStore();

const pageError = ref('');
const busyId = ref<string | null>(null);
const copiedTrackingId = ref<string | null>(null);
const receiptUrls = reactive<Record<string, string>>({});
let unsubscribeSse: (() => void) | null = null;

async function handleReceiptUpload(order: OrderDto, event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  if (!file) return;
  pageError.value = '';
  busyId.value = order.id;
  try {
    const uploaded = await uploadClientOrderMedia(order.master_slug, file);
    receiptUrls[order.id] = uploaded.url;
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось загрузить чек';
  } finally {
    busyId.value = null;
    input.value = '';
  }
}

async function copyTracking(orderId: string, tracking: string) {
  try {
    await navigator.clipboard.writeText(tracking);
    copiedTrackingId.value = orderId;
    window.setTimeout(() => {
      if (copiedTrackingId.value === orderId) copiedTrackingId.value = null;
    }, 2000);
  } catch {
    // ignore clipboard restrictions
  }
}

function formatDate(iso: string): string {
  const dt = new Date(iso);
  if (Number.isNaN(dt.getTime())) return '';
  return dt.toLocaleDateString('ru-RU', { day: '2-digit', month: 'short', hour: '2-digit', minute: '2-digit' });
}

async function handleMarkPaid(order: OrderDto) {
  pageError.value = '';
  busyId.value = order.id;
  try {
    await orders.clientMarkPaid(order.id, receiptUrls[order.id]);
    delete receiptUrls[order.id];
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось отправить отметку оплаты';
  } finally {
    busyId.value = null;
  }
}

async function handleCancel(order: OrderDto) {
  pageError.value = '';
  busyId.value = order.id;
  try {
    await orders.clientCancel(order.id);
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось отменить заявку';
  } finally {
    busyId.value = null;
  }
}

onMounted(async () => {
  pageError.value = '';
  try {
    if (!auth.initialized) await auth.loadSession();
    if (auth.user) {
      await orders.loadClientOrders(false);
      unsubscribeSse = realtime.subscribe((ev) => {
        if (ev.type.startsWith('order.')) {
          void orders.loadClientOrders(false);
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
  max-width: 50ch;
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

@media (min-width: 640px) {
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

.master-link {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 44px;
  width: fit-content;
  color: var(--jade-ink);
  text-decoration: none;
  font-size: 13px;
  font-weight: 600;
}

.order-title {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  line-height: 1.28;
}

.info-block {
  padding: 14px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.finance-row {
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

.pay-hint {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 6px;
  padding-top: 8px;
  border-top: 1px solid var(--border);
  font-size: 13px;
  color: var(--ink-2);
}

.pay-amount {
  font-size: 17px;
  font-weight: 700;
  color: var(--jade-ink);
}

.pay-sub {
  font-size: 12px;
  color: var(--ink-3);
  text-wrap: balance;
}

.requisites {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.req-line {
  font-size: 13.5px;
  color: var(--ink-2);
  line-height: 1.45;
}

.ext-link {
  color: var(--jade-ink);
  font-weight: 600;
  text-decoration: underline;
}

.payment-qr-box {
  width: 144px;
  padding: 8px;
  border-radius: var(--r-s);
  background: #ffffff;
  border: 1px solid var(--border);
}

.payment-qr-img {
  width: 100%;
  height: auto;
  display: block;
}

.receipt-upload-btn {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0 12px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface-muted);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}

.receipt-upload-btn:focus-within {
  outline: 2px solid var(--jade);
  outline-offset: 2px;
}

.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
}

.tracking-btn {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  background: var(--jade-tint);
  color: var(--jade-ink);
  font-size: 13.5px;
  font-weight: 600;
  width: fit-content;
}

.copied-hint {
  font-size: 12px;
  opacity: 0.85;
}

.order-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.actions-left {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.text-btn {
  min-height: 44px;
  padding: 0 10px;
  border-radius: var(--r-s);
  font-size: 13px;
  font-weight: 600;
}

.text-btn.is-danger {
  color: var(--danger);
  margin-left: auto;
}

.load-more-wrap {
  display: flex;
  justify-content: center;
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
