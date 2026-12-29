<template>
  <article class="product-card">
    <div class="media-box">
      <img :src="item.photo" :alt="item.title" class="media-img" loading="lazy" />
    </div>
    <div class="card-body">
      <div class="meta-top">
        <StatusBadge :tone="categoryTone" :shape="categoryShape">
          {{ item.categoryLabel }}
        </StatusBadge>
        <span class="lead-time">{{ item.leadTime }}</span>
      </div>
      <h3 class="item-title">{{ item.title }}</h3>
      <p class="item-desc">{{ item.desc }}</p>
      <slot name="extra" />
      <div class="card-foot">
        <div>
          <div class="item-price display-num">
            {{ item.pricePrefix }}{{ formatMoney(item.price) }} ₽
          </div>
          <div class="item-prepay">{{ item.prepayLabel }}</div>
        </div>
        <slot name="action" />
      </div>
    </div>
  </article>
</template>

<script setup>
import { computed } from 'vue';
import StatusBadge from './StatusBadge.vue';

const props = defineProps({
  item: { type: Object, required: true },
});

const categoryTone = computed(() => {
  const map = { ready: 'jade', custom: 'info', service: 'warn', learning: 'cyan' };
  return map[props.item.category] || 'neutral';
});

const categoryShape = computed(() => {
  const map = { ready: 'square', custom: 'dot', service: 'dot', learning: 'ring' };
  return map[props.item.category] || 'dot';
});

function formatMoney(v) {
  return Number(v).toLocaleString('ru-RU');
}
</script>

<style scoped>
.product-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  overflow: hidden;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  transition: transform var(--t-ui) var(--ease-out), border-color var(--t-ui) ease;
}

@media (hover: hover) and (pointer: fine) {
  .product-card:hover {
    border-color: var(--border-strong);
    transform: translateY(-2px);
  }
}

.media-box {
  aspect-ratio: 4 / 3;
  background: var(--surface-muted);
  overflow: hidden;
}

.media-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.card-body {
  padding: 15px 16px 16px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  flex: 1;
}

.meta-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.lead-time {
  font-size: var(--fs-cap);
  color: var(--ink-3);
}

.item-title {
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 600;
  letter-spacing: -0.02em;
  line-height: 1.25;
}

.item-desc {
  font-size: 13px;
  color: var(--ink-2);
  line-height: 1.45;
}

.card-foot {
  margin-top: auto;
  padding-top: 12px;
  border-top: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.item-price {
  font-size: 17px;
  font-weight: 700;
}

.item-prepay {
  font-size: var(--fs-cap);
  color: var(--ink-3);
  margin-top: 1px;
}
</style>
