<template>
  <div class="screen view-enter" :class="{ 'is-desktop': state.viewportMode === 'desktop' }">
    <div v-if="clientOrders.length === 0" class="empty-box">
      <div class="empty-title">У вас пока нет активных заказов</div>
      <div class="empty-sub">Выберите мастера в «Моих мастерах» и отправьте заявку на витрине.</div>
    </div>

    <div class="orders-grid">
      <article v-for="ord in clientOrders" :key="ord.id" class="order-card">
        <div class="ord-top-meta">
          <StatusBadge :tone="statusTone(ord)" :shape="statusShape(ord)">
            {{ statusText(ord) }}
          </StatusBadge>
          <span class="ord-deadline">{{ ord.deadline }}</span>
        </div>

        <div class="ord-main">
          <h3 class="ord-title">{{ ord.title }}</h3>
          <div class="ord-sub">Мастер: {{ ord.masterName }}</div>
        </div>

        <div class="ord-finance">
          <div class="price-line">
            <span class="display-num ord-price">{{ formatPrice(ord.amount) }} ₽</span>
            <span v-if="ord.bonusUsed > 0" class="ord-old-price num">
              {{ formatPrice(ord.amount + ord.bonusUsed) }} ₽
            </span>
            <span v-if="ord.bonusUsed > 0" class="ord-bonus-inline num">
              списано {{ ord.bonusUsed }} б.
            </span>
          </div>
          <div v-if="ord.paymentStatus === 'paid'" class="ord-fin-sub">Оплачено полностью</div>
          <div v-else-if="ord.remainderAmount > 0 && ord.paymentStatus === 'partial'" class="ord-fin-sub num">
            Предоплата внесена · остаток {{ formatPrice(ord.remainderAmount) }} ₽
          </div>
          <div v-else-if="ord.prepayAmount > 0" class="ord-fin-sub num">
            К предоплате: {{ formatPrice(ord.prepayAmount) }} ₽
          </div>
          <div v-else class="ord-fin-sub">Оплата при получении</div>
        </div>

        <OrderStepper
          :stage="ord.stage"
          :completed="ord.completed"
          :waiting-pay="ord.paymentStatus === 'unpaid' || ord.paymentStatus === 'marked' || ord.paymentStatus === 'remainder_marked'"
          :labels="ord.kind === 'service' ? ['Заявка', 'Подтверждён', 'Проведён'] : ['Заявка', 'Оплата', 'В работе', 'Передача']"
        />

        <!-- Детали получения (после уведомления мастера) -->
        <div v-if="ord.kind === 'item' && ord.handoverNotified" class="handover-card">
          <div class="ho-head">
            <AppIcon :name="ord.deliveryMethod === 'shipping' ? 'box' : 'store'" :size="15" />
            <strong>
              {{ ord.deliveryMethod === 'shipping' ? `Отправлено (${ord.deliveryCarrier})` : 'Заказ готов к самовывозу' }}
            </strong>
          </div>
          <div class="ho-body">
            <template v-if="ord.deliveryMethod === 'shipping'">
              <span>Трек-номер: <strong class="num">{{ ord.trackingNumber || 'уточняется у мастера' }}</strong></span>
              <BaseButton
                v-if="ord.trackingNumber"
                variant="secondary"
                size="sm"
                @click="copyText(ord.trackingNumber, `Трек-номер ${ord.trackingNumber} скопирован`)"
              >
                <AppIcon name="copy" :size="14" />
                Трек
              </BaseButton>
            </template>
            <template v-else>
              <span>{{ ord.pickupNote || 'Свяжитесь с мастером для выбора времени получения.' }}</span>
            </template>
          </div>
        </div>

        <!-- Реквизиты прямой оплаты (при первичной оплате или доплате остатка) -->
        <div v-if="showPaymentBox(ord)" class="pay-info">
          <div class="pay-title">
            {{
              ord.paymentStatus === 'partial' || ord.paymentStatus === 'remainder_marked'
                ? `Доплата остатка ${formatPrice(ord.remainderAmount)} ₽ напрямую мастеру`
                : 'Реквизиты прямой оплаты мастеру'
            }}
          </div>
          <div class="pay-line num">
            {{ state.settings.paymentPhone }} · {{ state.settings.paymentBank }}
          </div>
          <p class="pay-legal">
            Перевод направляется напрямую мастеру. Платформа не принимает оплату и не участвует в расчётах.
          </p>
        </div>

        <div v-if="showFooter(ord)" class="ord-foot">
          <BaseButton
            v-if="showPaymentBox(ord)"
            variant="secondary"
            size="sm"
            class="foot-btn"
            @click="copyText(state.settings.paymentPhone, `Номер ${state.settings.paymentPhone} скопирован`)"
          >
            <AppIcon name="copy" :size="15" />
            Телефон
          </BaseButton>
          <BaseButton
            v-if="ord.paymentStatus === 'unpaid'"
            variant="jade"
            size="sm"
            class="foot-btn"
            @click="clientMarkPaid(ord.id)"
          >
            Я оплатил
          </BaseButton>
          <BaseButton
            v-else-if="ord.paymentStatus === 'partial' && ord.remainderAmount > 0 && ord.handoverNotified"
            variant="jade"
            size="sm"
            class="foot-btn"
            @click="clientMarkPaid(ord.id)"
          >
            Я оплатил остаток {{ formatPrice(ord.remainderAmount) }} ₽
          </BaseButton>
          <BaseButton
            v-else-if="ord.paymentStatus === 'marked' || ord.paymentStatus === 'remainder_marked'"
            variant="soft"
            size="sm"
            class="foot-btn"
            disabled
          >
            Отмечено · мастер сверяет
          </BaseButton>
        </div>
      </article>
    </div>
  </div>
</template>

<script setup>
import { computed } from 'vue';
import { state, clientMarkPaid, showToast } from '../../store/appStore';
import StatusBadge from '../../ui/components/StatusBadge.vue';
import OrderStepper from '../../ui/components/OrderStepper.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import AppIcon from '../../ui/components/AppIcon.vue';

const clientOrders = computed(() => state.orders.filter(o => o.isCurrentClient));

function showPaymentBox(ord) {
  if (ord.completed) return false;
  if (ord.paymentStatus === 'unpaid' || ord.paymentStatus === 'marked') return true;
  if (ord.paymentStatus === 'remainder_marked') return true;
  if (ord.paymentStatus === 'partial' && ord.remainderAmount > 0 && ord.handoverNotified) return true;
  return false;
}

function showFooter(ord) {
  return (
    showPaymentBox(ord) ||
    ord.paymentStatus === 'unpaid' ||
    ord.paymentStatus === 'marked' ||
    ord.paymentStatus === 'remainder_marked'
  );
}

function statusTone(ord) {
  if (ord.completed) return 'jade';
  if (ord.paymentStatus === 'unpaid') return 'warn';
  if (ord.paymentStatus === 'marked' || ord.paymentStatus === 'remainder_marked') return 'info';
  if (ord.handoverNotified || ord.paymentStatus === 'paid') return 'jade';
  return 'info';
}

function statusShape(ord) {
  if (ord.completed || ord.handoverNotified) return 'square';
  if (ord.paymentStatus === 'unpaid') return 'ring';
  return 'dot';
}

function statusText(ord) {
  if (ord.completed) return ord.kind === 'service' ? 'Занятие проведено' : 'Заказ получен';
  if (ord.paymentStatus === 'unpaid') return 'Ожидает прямой оплаты мастеру';
  if (ord.paymentStatus === 'marked') return 'Вы отметили оплату · мастер проверяет';
  if (ord.paymentStatus === 'remainder_marked') return 'Вы отметили доплату · мастер проверяет';
  if (ord.handoverNotified) {
    return ord.deliveryMethod === 'shipping' ? 'Отправлен доставкой' : 'Готов к самовывозу';
  }
  if (ord.kind === 'service') return ord.stage === 0 ? 'Заявка отправлена' : 'Запись подтверждена';
  if (ord.stage === 2) return 'В работе у мастера';
  return 'Заявка принята';
}

function copyText(value, message) {
  if (navigator.clipboard) navigator.clipboard.writeText(value).catch(() => {});
  showToast(message);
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
.screen { display: flex; flex-direction: column; gap: 14px; }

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

.ord-top-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  flex-wrap: wrap;
}

.ord-deadline { font-size: 12px; font-weight: 600; color: var(--ink-3); white-space: nowrap; }

.ord-title {
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 700;
  letter-spacing: -0.02em;
  line-height: 1.25;
}

.ord-sub { font-size: 13px; color: var(--ink-3); margin-top: 3px; }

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

.ord-price { font-size: 18px; font-weight: 700; line-height: 1.15; white-space: nowrap; }
.ord-old-price { font-size: 13px; color: var(--ink-3); text-decoration: line-through; white-space: nowrap; }
.ord-bonus-inline { font-size: 12.5px; font-weight: 600; color: var(--jade-ink); white-space: nowrap; }
.ord-fin-sub { font-size: 12px; color: var(--ink-3); line-height: 1.38; }

.handover-card {
  padding: 12px 13px;
  border-radius: var(--r-m);
  background: var(--jade-tint);
  color: var(--jade-ink);
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
}

.ho-head { display: inline-flex; align-items: center; gap: 6px; }

.ho-body {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  flex-wrap: wrap;
  color: var(--ink);
}

.pay-info {
  padding: 12px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.pay-title { font-size: var(--fs-cap); font-weight: 600; color: var(--ink-2); }
.pay-line { font-size: 14px; font-weight: 700; margin-top: 3px; }
.pay-legal { font-size: var(--fs-cap); color: var(--ink-3); margin-top: 4px; }

.ord-foot {
  padding-top: 10px;
  border-top: 1px solid var(--border);
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  justify-content: flex-end;
  margin-top: auto;
}

.screen:not(.is-desktop) .foot-btn {
  flex: 1;
}

.empty-box {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 32px 20px;
  text-align: center;
}
.empty-title { font-weight: 600; }
.empty-sub { font-size: 13px; color: var(--ink-3); margin-top: 4px; }
</style>
