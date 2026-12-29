<template>
  <div class="stepper" role="group" aria-label="Этап заказа">
    <div class="bars" :style="{ gridTemplateColumns: `repeat(${labels.length}, 1fr)` }">
      <span
        v-for="(label, idx) in labels"
        :key="label"
        class="seg"
        :class="segmentClass(idx)"
      ></span>
    </div>
    <div class="labels">
      <span
        v-for="(label, idx) in labels"
        :key="label"
        class="lbl"
        :class="{ 'is-current': !completed && idx === stage, 'is-done': completed }"
      >{{ label }}</span>
    </div>
  </div>
</template>

<script setup>
const props = defineProps({
  stage: { type: Number, required: true },
  completed: { type: Boolean, default: false },
  waitingPay: { type: Boolean, default: false },
  labels: {
    type: Array,
    default: () => ['Заявка', 'Оплата', 'В работе', 'Передача'],
  },
});

function segmentClass(idx) {
  if (props.completed) return 'is-done';
  if (idx < props.stage) return 'is-done';
  if (idx === props.stage) return props.waitingPay ? 'is-wait' : 'is-active';
  return '';
}
</script>

<style scoped>
.stepper {
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.bars {
  display: grid;
  gap: 5px;
}

.seg {
  height: 5px;
  border-radius: 3px;
  background: var(--surface-muted);
  transition: background-color var(--t-ui) var(--ease-out);
}

.seg.is-done { background: var(--jade-bright); }
.seg.is-active { background: var(--primary); }
.seg.is-wait { background: var(--warn); }

.labels {
  display: flex;
  justify-content: space-between;
  font-size: var(--fs-micro);
  color: var(--ink-3);
}

.lbl.is-current {
  color: var(--ink);
  font-weight: 600;
}

.lbl.is-done {
  color: var(--jade-ink);
  font-weight: 600;
}
</style>
