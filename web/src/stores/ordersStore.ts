import { defineStore } from 'pinia';
import { ref } from 'vue';
import {
  cancelClientOrder,
  cancelMasterOrder,
  completeMasterOrder,
  confirmMasterOrderPayment,
  createClientOrder,
  listClientOrders,
  listMasterOrders,
  markClientOrderPaid,
  notifyMasterOrderHandover,
  startMasterOrderWork,
  type CreateOrderRequest,
  type NotifyHandoverRequest,
  type OrderDto,
} from '../api/client';

export type OrderStatusTone = 'jade' | 'warn' | 'info' | 'cyan' | 'danger' | 'neutral';
export type OrderStatusShape = 'dot' | 'ring' | 'square' | 'check';

export interface OrderStatusMeta {
  label: string;
  tone: OrderStatusTone;
  shape: OrderStatusShape;
}

export function orderStatusMeta(status: string, itemKind: string): OrderStatusMeta {
  switch (status) {
    case 'new':
      return { label: 'Новая заявка', tone: 'info', shape: 'dot' };
    case 'awaiting_payment':
      return { label: 'Ожидает оплаты', tone: 'warn', shape: 'ring' };
    case 'paid_prepay':
      return { label: 'Предоплата получена', tone: 'jade', shape: 'check' };
    case 'in_progress':
      return { label: 'В работе', tone: 'info', shape: 'square' };
    case 'ready_handover':
      return { label: 'Готов к передаче', tone: 'jade', shape: 'check' };
    case 'confirmed':
      return { label: 'Запись подтверждена', tone: 'jade', shape: 'check' };
    case 'completed':
      return {
        label: itemKind === 'service' ? 'Проведён' : 'Выдан',
        tone: 'jade',
        shape: 'check',
      };
    case 'cancelled':
      return { label: 'Отменён', tone: 'danger', shape: 'ring' };
    default:
      return { label: status, tone: 'neutral', shape: 'dot' };
  }
}

export function deliveryMethodLabel(method: string): string {
  switch (method) {
    case 'cdek':
      return 'СДЭК (оплата доставки при получении)';
    case 'post':
      return 'Почта России (оплата доставки при получении)';
    default:
      return 'Самовывоз';
  }
}

export function formatExactKopeks(kopeks: number): string {
  const rubles = Math.floor(kopeks / 100);
  const k = Math.abs(kopeks % 100);
  const rubStr = new Intl.NumberFormat('ru-RU').format(rubles);
  if (k === 0) return `${rubStr}\u00A0₽`;
  return `${rubStr},${String(k).padStart(2, '0')}\u00A0₽`;
}

/** Сумма к переводу с копеечной подсказкой для ручной сверки СБП (например, 840,37 ₽). */
export function suggestedTransferKopeks(order: OrderDto): number {
  const base =
    order.paid_kopeks < order.prepay_kopeks
      ? order.prepay_kopeks - order.paid_kopeks
      : order.remaining_kopeks;
  if (base <= 0) return 0;
  if (order.kopek_hint > 0 && base % 100 === 0) {
    return base + order.kopek_hint;
  }
  return base;
}

export const useOrdersStore = defineStore('orders', () => {
  const masterOrders = ref<OrderDto[]>([]);
  const masterNextCursor = ref<string | null>(null);
  const masterLoading = ref(false);
  const masterLoaded = ref(false);
  const activeStatusFilter = ref<string>('all');
  const activePaymentFilter = ref<string>('all');
  const searchQuery = ref<string>('');

  const clientOrders = ref<OrderDto[]>([]);
  const clientNextCursor = ref<string | null>(null);
  const clientLoading = ref(false);
  const clientLoaded = ref(false);

  function upsertInList(list: OrderDto[], updated: OrderDto): OrderDto[] {
    const idx = list.findIndex((o) => o.id === updated.id);
    if (idx === -1) return [updated, ...list];
    const copy = [...list];
    copy[idx] = updated;
    return copy;
  }

  async function loadMasterOrders(
    status = activeStatusFilter.value,
    append = false,
    paymentState = activePaymentFilter.value,
    q = searchQuery.value
  ) {
    masterLoading.value = true;
    activeStatusFilter.value = status;
    activePaymentFilter.value = paymentState;
    searchQuery.value = q;
    try {
      const page = await listMasterOrders({
        status,
        paymentState,
        q,
        cursor: append ? (masterNextCursor.value ?? undefined) : undefined,
        limit: 20,
      });
      masterOrders.value = append ? [...masterOrders.value, ...page.items] : page.items;
      masterNextCursor.value = page.next_cursor ?? null;
      masterLoaded.value = true;
    } finally {
      masterLoading.value = false;
    }
  }

  async function loadClientOrders(append = false) {
    clientLoading.value = true;
    try {
      const page = await listClientOrders(
        append ? (clientNextCursor.value ?? undefined) : undefined,
        20
      );
      clientOrders.value = append ? [...clientOrders.value, ...page.items] : page.items;
      clientNextCursor.value = page.next_cursor ?? null;
      clientLoaded.value = true;
    } finally {
      clientLoading.value = false;
    }
  }

  async function submitClientOrder(payload: CreateOrderRequest, idempotencyKey?: string) {
    const created = await createClientOrder(payload, idempotencyKey);
    clientOrders.value = upsertInList(clientOrders.value, created);
    return created;
  }

  async function clientMarkPaid(id: string, receiptUrl?: string) {
    const updated = await markClientOrderPaid(id, receiptUrl);
    clientOrders.value = upsertInList(clientOrders.value, updated);
    return updated;
  }

  async function clientCancel(id: string) {
    const updated = await cancelClientOrder(id);
    clientOrders.value = upsertInList(clientOrders.value, updated);
    return updated;
  }

  async function masterConfirmPayment(
    id: string,
    amountKopeks: number,
    expectedPaidKopeks: number
  ) {
    const updated = await confirmMasterOrderPayment(id, {
      amount_kopeks: amountKopeks,
      expected_paid_kopeks: expectedPaidKopeks,
    });
    masterOrders.value = upsertInList(masterOrders.value, updated);
    return updated;
  }

  async function masterStartWork(id: string) {
    const updated = await startMasterOrderWork(id);
    masterOrders.value = upsertInList(masterOrders.value, updated);
    return updated;
  }

  async function masterNotifyHandover(id: string, payload: NotifyHandoverRequest) {
    const updated = await notifyMasterOrderHandover(id, payload);
    masterOrders.value = upsertInList(masterOrders.value, updated);
    return updated;
  }

  async function masterComplete(id: string) {
    const updated = await completeMasterOrder(id);
    masterOrders.value = upsertInList(masterOrders.value, updated);
    return updated;
  }

  async function masterCancel(id: string) {
    const updated = await cancelMasterOrder(id);
    masterOrders.value = upsertInList(masterOrders.value, updated);
    return updated;
  }

  function reset() {
    masterOrders.value = [];
    masterNextCursor.value = null;
    masterLoaded.value = false;
    activeStatusFilter.value = 'all';
    activePaymentFilter.value = 'all';
    searchQuery.value = '';
    clientOrders.value = [];
    clientNextCursor.value = null;
    clientLoaded.value = false;
  }

  return {
    masterOrders,
    masterNextCursor,
    masterLoading,
    masterLoaded,
    activeStatusFilter,
    activePaymentFilter,
    searchQuery,
    clientOrders,
    clientNextCursor,
    clientLoading,
    clientLoaded,
    loadMasterOrders,
    loadClientOrders,
    submitClientOrder,
    clientMarkPaid,
    clientCancel,
    masterConfirmPayment,
    masterStartWork,
    masterNotifyHandover,
    masterComplete,
    masterCancel,
    reset,
  };
});
