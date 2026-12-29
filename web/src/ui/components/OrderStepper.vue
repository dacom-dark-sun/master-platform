<template>
  <div class="order-stepper" :aria-label="ariaLabel">
    <div class="bars" :class="{ 'is-three': steps.length === 3 }">
      <span
        v-for="(step, idx) in steps"
        :key="step"
        class="bar"
        :class="{
          'is-done': idx < activeIndex || status === 'completed',
          'is-current': idx === activeIndex && status !== 'completed' && status !== 'cancelled',
          'is-cancelled': status === 'cancelled',
        }"
      ></span>
    </div>
    <div class="labels" :class="{ 'is-three': steps.length === 3 }">
      <span
        v-for="(step, idx) in steps"
        :key="step"
        class="step-label"
        :class="{
          'is-active': idx <= activeIndex && status !== 'cancelled',
          'is-current': idx === activeIndex && status !== 'completed' && status !== 'cancelled',
        }"
      >
        {{ step }}
      </span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';

const props = defineProps<{
  itemKind: string;
  status: string;
}>();

const steps = computed(() =>
  props.itemKind === 'service'
    ? ['Заявка', 'Подтверждён', 'Проведён']
    : ['Заявка', 'Оплата', 'В работе', 'Передача']
);

const activeIndex = computed(() => {
  if (props.itemKind === 'service') {
    switch (props.status) {
      case 'new':
      case 'awaiting_payment':
        return 0;
      case 'confirmed':
        return 1;
      case 'completed':
        return 2;
      default:
        return -1;
    }
  }
  switch (props.status) {
    case 'new':
      return 0;
    case 'awaiting_payment':
    case 'paid_prepay':
      return 1;
    case 'in_progress':
      return 2;
    case 'ready_handover':
    case 'completed':
      return 3;
    default:
      return -1;
  }
});

const ariaLabel = computed(() => `Этап заказа: ${steps.value[Math.max(0, activeIndex.value)] ?? ''}`);
</script>

<style scoped>
.order-stepper {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.bars {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 6px;
}

.bars.is-three {
  grid-template-columns: repeat(3, 1fr);
}

.bar {
  height: 4px;
  border-radius: var(--r-pill);
  background: var(--border-strong);
  transition: background-color 180ms ease;
}

.bar.is-done {
  background: var(--jade);
}

.bar.is-current {
  background: var(--primary);
}

.bar.is-cancelled {
  background: var(--danger-tint);
}

.labels {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 6px;
}

.labels.is-three {
  grid-template-columns: repeat(3, 1fr);
}

.step-label {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--ink-3);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.step-label.is-active {
  color: var(--jade-ink);
}

.step-label.is-current {
  color: var(--ink);
}
</style>
