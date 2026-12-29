<template>
  <div class="screen view-enter" :class="{ 'is-desktop': state.viewportMode === 'desktop' }">
    <section class="store-banner">
      <div class="banner-info">
        <div class="banner-url">masters.ru/@{{ state.settings.slug }}</div>
        <div class="banner-meta">
          {{ state.settings.indexedInSearch ? 'Открыта для поиска' : 'Скрыта от поисковиков' }}
          · {{ annaItems.length }} позиции
        </div>
      </div>
      <div class="banner-actions">
        <BaseButton variant="secondary" size="sm" @click="copyLink">
          <AppIcon name="copy" :size="15" />
          Ссылка
        </BaseButton>
        <BaseButton variant="jade" size="sm" @click="openStorefront('anna')">
          Глазами клиента
          <AppIcon name="arrow-right" :size="15" />
        </BaseButton>
      </div>
    </section>

    <div class="toolbar">
      <div class="chips" role="tablist" aria-label="Категории витрины">
        <button
          v-for="cat in categories"
          :key="cat.id"
          type="button"
          class="chip"
          :class="{ 'is-active': selectedCat === cat.id }"
          @click="selectedCat = cat.id"
        >
          {{ cat.label }}
        </button>
      </div>
      <BaseButton variant="primary" size="sm" class="add-btn" @click="openAddItemSheet">
        <AppIcon name="plus" :size="15" />
        Добавить позицию
      </BaseButton>
    </div>

    <div class="catalog-grid">
      <ProductCard v-for="it in filteredItems" :key="it.id" :item="it">
        <template #action>
          <BaseButton variant="soft" size="sm" @click="openEditItemSheet(it.id)">
            Править
          </BaseButton>
        </template>
      </ProductCard>
    </div>
  </div>
</template>

<script setup>
import { ref, computed } from 'vue';
import { state, openStorefront, openAddItemSheet, openEditItemSheet, showToast } from '../../store/appStore';
import ProductCard from '../../ui/components/ProductCard.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import AppIcon from '../../ui/components/AppIcon.vue';

const selectedCat = ref('all');
const categories = [
  { id: 'all', label: 'Все' },
  { id: 'ready', label: 'В наличии' },
  { id: 'custom', label: 'На заказ' },
  { id: 'learning', label: 'Обучение' },
];

const annaItems = computed(() => state.items.filter(i => i.masterId === 'anna'));
const filteredItems = computed(() =>
  selectedCat.value === 'all'
    ? annaItems.value
    : annaItems.value.filter(i => i.category === selectedCat.value)
);

function copyLink() {
  const url = `https://masters.ru/@${state.settings.slug}`;
  if (navigator.clipboard) navigator.clipboard.writeText(url).catch(() => {});
  showToast(`Ссылка ${url} скопирована`);
}
</script>

<style scoped>
.screen { display: flex; flex-direction: column; gap: 14px; }

.store-banner {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 15px 18px;
  box-shadow: var(--shadow-card);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.banner-url {
  font-family: var(--font-display);
  font-size: 15.5px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.banner-meta {
  font-size: 12.5px;
  color: var(--ink-3);
  margin-top: 2px;
}

.banner-actions { display: flex; gap: 8px; flex-wrap: wrap; }

.toolbar {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.screen.is-desktop .toolbar {
  flex-direction: row;
  align-items: center;
  justify-content: space-between;
}

.chips {
  display: flex;
  gap: 6px;
  flex-wrap: nowrap;
  overflow-x: auto;
  scrollbar-width: none;
  padding-bottom: 2px;
}
.chips::-webkit-scrollbar { display: none; }

.chip {
  flex-shrink: 0;
  white-space: nowrap;
  min-height: 36px;
  padding: 0 14px;
  border-radius: var(--r-pill);
  background: var(--surface);
  border: 1px solid var(--border);
  font-size: 13px;
  font-weight: 500;
  color: var(--ink-2);
}

.chip.is-active {
  background: var(--primary);
  color: var(--on-primary);
  border-color: var(--primary);
}

.screen:not(.is-desktop) .add-btn {
  width: 100%;
}

.catalog-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 16px;
}

.screen.is-desktop .catalog-grid {
  grid-template-columns: repeat(3, 1fr);
}
</style>
