<template>
  <div class="screen view-enter" :class="{ 'is-desktop': state.viewportMode === 'desktop' }">
    <QrPassCard
      :qr="activeQr"
      @open="id => (state.qrSheetId = id)"
      @manage="state.masterTab = 'qr'"
    />

    <div class="filter-bar">
      <button
        v-for="f in filters"
        :key="f.id"
        class="chip"
        :class="{ 'is-active': activeFilter === f.id }"
        @click="activeFilter = f.id"
      >
        {{ f.label }}
        <span class="chip-num num">{{ f.count }}</span>
      </button>
    </div>

    <div v-if="filteredOrders.length === 0" class="empty-box">
      <div class="empty-title">Заказов в этом фильтре нет</div>
      <div class="empty-sub">Переключите фильтр или покажите клиенту свой QR-код.</div>
    </div>

    <div class="orders-grid">
      <article
        v-for="ord in filteredOrders"
        :key="ord.id"
        class="order-card"
        :class="{ 'is-completed': ord.completed }"
      >
        <div class="ord-top-meta">
          <StatusBadge :tone="statusTone(ord)" :shape="statusShape(ord)">
            {{ statusLabel(ord) }}
          </StatusBadge>
          <span class="ord-deadline">{{ ord.deadline }}</span>
        </div>

        <div class="ord-main">
          <h3 class="ord-title">{{ ord.title }}</h3>
          <div class="ord-client">
            {{ ord.clientName }} · {{ ord.sourceTag }}
          </div>
        </div>

        <div class="ord-finance">
          <div class="price-line">
            <span class="ord-price display-num">{{ formatPrice(ord.amount) }} ₽</span>
            <span v-if="ord.bonusUsed > 0" class="ord-old-price num">
              {{ formatPrice(ord.amount + ord.bonusUsed) }} ₽
            </span>
            <span v-if="ord.bonusUsed > 0" class="ord-bonus-inline num">
              списано {{ ord.bonusUsed }} б.
            </span>
          </div>
          <div class="ord-sub num">
            <template v-if="ord.paymentStatus === 'paid'">Оплачен полностью</template>
            <template v-else-if="ord.paymentStatus === 'partial' || ord.paymentStatus === 'remainder_marked'">
              Предоплата {{ formatPrice(ord.prepayAmount) }} ₽ · остаток {{ formatPrice(ord.remainderAmount) }} ₽
            </template>
            <template v-else-if="ord.prepayAmount > 0 && ord.remainderAmount > 0">
              Предоплата {{ formatPrice(ord.prepayAmount) }} ₽ · остаток {{ formatPrice(ord.remainderAmount) }} ₽
            </template>
            <template v-else-if="ord.prepayAmount === 0">Оплата на месте / при получении</template>
            <template v-else>Предоплата 100 %</template>
            <template v-if="ord.receiptAttached"> · чек прикреплён</template>
          </div>
        </div>

        <OrderStepper
          :stage="ord.stage"
          :completed="ord.completed"
          :waiting-pay="isWaitingPayment(ord)"
          :labels="stepperLabels(ord)"
        />

        <!-- Информация о передаче / доставке (когда изделие готово или отправлено) -->
        <div v-if="ord.kind === 'item' && ord.handoverNotified" class="handover-box">
          <div class="ho-head">
            <AppIcon :name="ord.deliveryMethod === 'shipping' ? 'box' : 'store'" :size="15" />
            <strong>
              {{ ord.deliveryMethod === 'shipping' ? `Отправка: ${ord.deliveryCarrier}` : 'Самовывоз из мастерской' }}
            </strong>
          </div>
          <div class="ho-detail">
            <template v-if="ord.deliveryMethod === 'shipping'">
              Трек-номер: <span class="num">{{ ord.trackingNumber || 'уточняется' }}</span>
            </template>
            <template v-else>
              {{ ord.pickupNote || 'Адрес уточнён с клиентом' }}
            </template>
          </div>
        </div>

        <p v-if="ord.note" class="ord-note">{{ ord.note }}</p>

        <div class="ord-foot">
          <!-- 1. Завершённый заказ -->
          <div v-if="ord.completed" class="done-note">
            <AppIcon name="check" :size="15" />
            {{ ord.kind === 'service' ? 'Занятие проведено и закрыто' : 'Передан клиенту и закрыт' }}
          </div>

          <!-- 2. Ожидает подтверждения предоплаты / полной оплаты -->
          <BaseButton
            v-else-if="ord.paymentStatus === 'marked' || ord.paymentStatus === 'unpaid'"
            variant="jade"
            size="sm"
            class="ord-cta"
            @click="confirmOrderPayment(ord.id)"
          >
            <AppIcon name="check" :size="15" />
            {{
              ord.prepayAmount > 0 && ord.remainderAmount > 0
                ? `Подтвердить предоплату ${formatPrice(ord.prepayAmount)} ₽`
                : `Подтвердить оплату ${formatPrice(ord.amount)} ₽`
            }}
          </BaseButton>

          <!-- 3. Новая заявка без предоплаты -->
          <BaseButton
            v-else-if="ord.stage === 0"
            variant="primary"
            size="sm"
            class="ord-cta"
            @click="startOrderWork(ord.id)"
          >
            {{ ord.kind === 'service' ? 'Подтвердить запись' : 'Взять в работу' }}
          </BaseButton>

          <!-- 4. Услуга / мастер-класс (подтверждена, ждёт проведения) -->
          <BaseButton
            v-else-if="ord.kind === 'service'"
            variant="jade"
            size="sm"
            class="ord-cta"
            @click="completeOrder(ord.id)"
          >
            <AppIcon name="check" :size="15" />
            {{ ord.remainderAmount > 0 ? `Оплата ${formatPrice(ord.remainderAmount)} ₽ и проведено` : 'Отметить проведённым' }}
          </BaseButton>

          <!-- 5. Изделие в работе → перевод к передаче с уведомлением клиента -->
          <BaseButton
            v-else-if="ord.stage === 2"
            variant="primary"
            size="sm"
            class="ord-cta"
            @click="openHandoverSheet(ord.id)"
          >
            <AppIcon name="send" :size="15" />
            Готов — оповестить клиента
          </BaseButton>

          <!-- 6. Изделие готово к выдаче / отправлено доставкой -->
          <div v-else class="foot-actions">
            <BaseButton
              v-if="ord.remainderAmount > 0"
              variant="jade"
              size="sm"
              class="ord-cta"
              @click="confirmOrderRemainder(ord.id)"
            >
              <AppIcon name="check" :size="15" />
              Доплата {{ formatPrice(ord.remainderAmount) }} ₽ получена
            </BaseButton>
            <BaseButton
              :variant="ord.remainderAmount > 0 ? 'secondary' : 'jade'"
              size="sm"
              class="ord-cta"
              @click="completeOrder(ord.id)"
            >
              <AppIcon name="check" :size="15" />
              {{ ord.deliveryMethod === 'shipping' ? 'Получен клиентом' : 'Выдан клиенту' }}
            </BaseButton>
          </div>
        </div>
      </article>
    </div>
  </div>
</template>

<script setup>
import { ref, computed } from 'vue';
import {
  state,
  activeQr,
  confirmOrderPayment,
  confirmOrderRemainder,
  startOrderWork,
  openHandoverSheet,
  completeOrder,
} from '../../store/appStore';
import QrPassCard from '../../ui/components/QrPassCard.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';
import OrderStepper from '../../ui/components/OrderStepper.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import AppIcon from '../../ui/components/AppIcon.vue';

const activeFilter = ref('all');

const masterOrders = computed(() => state.orders.filter(o => o.masterId === 'anna'));

const filters = computed(() => [
  { id: 'all', label: 'Все', count: masterOrders.value.length },
  {
    id: 'verify',
    label: 'Оплата',
    count: masterOrders.value.filter(o => !o.completed && isWaitingPayment(o)).length,
  },
  {
    id: 'work',
    label: 'В работе',
    count: masterOrders.value.filter(
      o => !o.completed && ((o.kind === 'item' && o.stage === 2) || (o.kind === 'service' && o.stage === 1))
    ).length,
  },
  {
    id: 'handover',
    label: 'К выдаче',
    count: masterOrders.value.filter(o => !o.completed && o.kind === 'item' && o.stage === 3).length,
  },
]);

const filteredOrders = computed(() => {
  if (activeFilter.value === 'verify') {
    return masterOrders.value.filter(o => !o.completed && isWaitingPayment(o));
  }
  if (activeFilter.value === 'work') {
    return masterOrders.value.filter(
      o => !o.completed && ((o.kind === 'item' && o.stage === 2) || (o.kind === 'service' && o.stage === 1))
    );
  }
  if (activeFilter.value === 'handover') {
    return masterOrders.value.filter(o => !o.completed && o.kind === 'item' && o.stage === 3);
  }
  return masterOrders.value;
});

function isWaitingPayment(ord) {
  return (
    ord.paymentStatus === 'marked' ||
    ord.paymentStatus === 'unpaid' ||
    ord.paymentStatus === 'remainder_marked'
  );
}

function stepperLabels(ord) {
  if (ord.kind === 'service') return ['Заявка', 'Подтверждён', 'Проведён'];
  return ['Заявка', 'Оплата', 'В работе', 'Передача'];
}

function statusTone(ord) {
  if (ord.completed) return 'jade';
  if (isWaitingPayment(ord)) return 'warn';
  if (ord.kind === 'item' && ord.stage === 3) return 'jade';
  return 'info';
}

function statusShape(ord) {
  if (ord.completed) return 'square';
  if (isWaitingPayment(ord)) return 'ring';
  if (ord.kind === 'item' && ord.stage === 3) return 'square';
  return 'dot';
}

function statusLabel(ord) {
  if (ord.completed) return ord.kind === 'service' ? 'Проведён' : 'Выполнен';
  if (ord.paymentStatus === 'marked') return 'Сверьте оплату в банке';
  if (ord.paymentStatus === 'remainder_marked') return 'Клиент отметил доплату';
  if (ord.paymentStatus === 'unpaid') return 'Ожидает предоплаты';
  if (ord.kind === 'service') return ord.stage === 0 ? 'Новая запись' : 'Запись подтверждена';
  if (ord.stage === 3) {
    return ord.deliveryMethod === 'shipping' ? 'Отправлен клиенту' : 'Готов к выдаче';
  }
  if (ord.stage === 2) return 'В работе';
  return 'Новая заявка';
}

function formatPrice(val) {
  const hasKopeks = Math.round(val * 100) % 100 !== 0;
  return Number(val).toLocaleString('ru-RU', {
    minimumFractionDigits: hasKopeks ? 2 : 0,
    maximumFractionDigits: 2,
  });
}
</script>

<style scoped>
.screen {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.filter-bar {
  display: flex;
  gap: 8px;
  overflow-x: auto;
  padding-bottom: 2px;
  scrollbar-width: none;
}
.filter-bar::-webkit-scrollbar { display: none; }

.chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 36px;
  padding: 0 13px;
  border-radius: var(--r-pill);
  background: var(--surface);
  border: 1px solid var(--border);
  font-size: 13px;
  font-weight: 500;
  color: var(--ink-2);
  white-space: nowrap;
  flex-shrink: 0;
  transition: background-color var(--t-ui) ease, color var(--t-ui) ease, border-color var(--t-ui) ease;
}

.chip.is-active {
  background: var(--primary);
  color: var(--on-primary);
  border-color: var(--primary);
}

.chip-num {
  font-size: var(--fs-cap);
  opacity: 0.78;
}

.orders-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 14px;
}

.screen.is-desktop .orders-grid {
  grid-template-columns: repeat(2, 1fr);
  gap: 18px;
}

.order-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 16px;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.order-card.is-completed {
  opacity: 0.8;
}

.ord-top-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  flex-wrap: wrap;
}

.ord-deadline {
  font-size: 12px;
  font-weight: 600;
  color: var(--ink-3);
  white-space: nowrap;
}

.ord-title {
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 700;
  letter-spacing: -0.02em;
  line-height: 1.25;
}

.ord-client {
  font-size: 13px;
  color: var(--ink-3);
  margin-top: 3px;
}

.ord-finance {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 11px 13px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.price-line {
  display: flex;
  align-items: baseline;
  gap: 8px;
  flex-wrap: wrap;
}

.ord-price {
  font-size: 18px;
  font-weight: 700;
  line-height: 1.15;
  white-space: nowrap;
}

.ord-old-price {
  font-size: 13px;
  color: var(--ink-3);
  text-decoration: line-through;
  white-space: nowrap;
}

.ord-bonus-inline {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--jade-ink);
  white-space: nowrap;
}

.ord-sub {
  font-size: 12px;
  color: var(--ink-3);
  line-height: 1.38;
}

.handover-box {
  padding: 10px 12px;
  border-radius: var(--r-m);
  background: var(--jade-tint);
  color: var(--jade-ink);
  font-size: 12.5px;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.ho-head {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.ho-detail {
  color: var(--ink);
}

.ord-note {
  font-size: 13px;
  color: var(--ink-2);
  line-height: 1.45;
}

.ord-foot {
  padding-top: 10px;
  border-top: 1px solid var(--border);
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-top: auto;
}

.foot-actions {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.screen.is-desktop .ord-foot {
  flex-direction: row;
  justify-content: flex-end;
}

.screen.is-desktop .foot-actions {
  flex-direction: row;
  flex-wrap: wrap;
  justify-content: flex-end;
}

.screen:not(.is-desktop) .ord-cta {
  width: 100%;
}

.done-note {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  font-weight: 600;
  color: var(--jade-ink);
}

.empty-box {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 32px 20px;
  text-align: center;
}

.empty-title { font-weight: 600; font-size: 15px; }
.empty-sub { font-size: 13px; color: var(--ink-3); margin-top: 4px; }
</style>
