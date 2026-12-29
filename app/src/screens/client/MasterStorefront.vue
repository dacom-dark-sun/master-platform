<template>
  <div class="screen view-enter" :class="{ 'is-desktop': state.viewportMode === 'desktop' }">
    <button type="button" class="back-btn" @click="state.clientTab = 'masters'">
      <AppIcon name="arrow-left" :size="17" />
      Назад в «Мои мастера»
    </button>

    <section class="hero-card">
      <div class="hero-top">
        <img :src="master.avatar" :alt="master.name" class="hero-avatar" />
        <div>
          <h2 class="hero-name">{{ master.name }}</h2>
          <p class="hero-bio">{{ master.role }} · {{ master.city }}</p>
        </div>
      </div>

      <div v-if="state.settings.bonusesEnabled" class="bonus-line">
        <div>
          <div class="b-lbl">Ваш баланс у этого мастера</div>
          <div class="b-val display-num">{{ master.bonusBalance }} баллов</div>
        </div>
        <StatusBadge tone="jade" shape="square">Скидка до {{ state.settings.bonusMaxRedeemPct }} %</StatusBadge>
      </div>
    </section>

    <!-- Анонимный мини-квиз без 152-ФЗ (включается в Профиле и настройках) -->
    <section v-if="state.settings.featureQuizzes && master.id === 'anna'" class="quiz-banner">
      <div class="quiz-left">
        <div class="quiz-icon" aria-hidden="true">
          <AppIcon name="clipboard" :size="19" />
        </div>
        <div>
          <div class="quiz-title">Мини-квиз · Подобрать керамику за 30 секунд</div>
          <div class="quiz-sub">2 коротких вопроса без регистрации и ввода контактов</div>
        </div>
      </div>
      <BaseButton variant="secondary" size="sm" @click="state.quizSheetOpen = true">
        Пройти
      </BaseButton>
    </section>

    <div class="chips">
      <button
        v-for="cat in categories"
        :key="cat.id"
        class="chip"
        :class="{ 'is-active': selectedCat === cat.id }"
        @click="selectedCat = cat.id"
      >
        {{ cat.label }}
      </button>
    </div>

    <div class="catalog-grid">
      <ProductCard v-for="it in filteredItems" :key="it.id" :item="it">
        <!-- Свободные окна для услуг и обучения (включается в настройках) -->
        <template v-if="state.settings.featureSlots && it.category === 'learning'" #extra>
          <div class="slots-block">
            <div class="slots-lbl">
              <AppIcon name="calendar" :size="13" />
              Ближайшие свободные окна:
            </div>
            <div class="slots-row">
              <button
                v-for="sl in demoSlots"
                :key="sl"
                type="button"
                class="slot-pill"
                @click="openOrderSheet(it, sl)"
              >
                {{ sl }}
              </button>
            </div>
          </div>
        </template>
        <template #action>
          <BaseButton variant="jade" size="sm" @click="openOrderSheet(it)">
            {{ actionLabel(it.category) }}
          </BaseButton>
        </template>
      </ProductCard>
    </div>
  </div>
</template>

<script setup>
import { ref, computed } from 'vue';
import { state, openOrderSheet } from '../../store/appStore';
import ProductCard from '../../ui/components/ProductCard.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';
import AppIcon from '../../ui/components/AppIcon.vue';

const selectedCat = ref('all');
const demoSlots = ['Сб 14:00', 'Вс 11:00', 'Вс 16:00'];

const master = computed(
  () => state.savedMasters.find(m => m.id === state.activeStorefrontId) || state.savedMasters[0]
);

const masterItems = computed(() => state.items.filter(i => i.masterId === master.value.id));

const categories = computed(() => {
  const base = [{ id: 'all', label: `Все (${masterItems.value.length})` }];
  if (masterItems.value.some(i => i.category === 'ready')) base.push({ id: 'ready', label: 'В наличии' });
  if (masterItems.value.some(i => i.category === 'custom')) base.push({ id: 'custom', label: 'На заказ' });
  if (masterItems.value.some(i => i.category === 'learning')) base.push({ id: 'learning', label: 'Обучение' });
  return base;
});

const filteredItems = computed(() =>
  selectedCat.value === 'all'
    ? masterItems.value
    : masterItems.value.filter(i => i.category === selectedCat.value)
);

function actionLabel(cat) {
  if (cat === 'custom') return 'Заявка';
  if (cat === 'learning') return 'Записаться';
  return 'Заказать';
}
</script>

<style scoped>
.screen { display: flex; flex-direction: column; gap: 16px; }

.back-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 13.5px;
  font-weight: 600;
  color: var(--ink-2);
  width: fit-content;
  min-height: 36px;
  padding: 0 4px;
  transition: color var(--t-ui) ease;
}
.back-btn:hover { color: var(--ink); }

.hero-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 18px;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.hero-top {
  display: flex;
  align-items: center;
  gap: 14px;
}

.hero-avatar {
  width: 60px;
  height: 60px;
  border-radius: 20px;
  object-fit: cover;
  border: 1px solid var(--border);
  flex-shrink: 0;
}

.hero-name {
  font-family: var(--font-display);
  font-size: 19px;
  font-weight: 700;
  letter-spacing: -0.025em;
}

.hero-bio {
  font-size: 13.5px;
  color: var(--ink-2);
  margin-top: 2px;
}

.bonus-line {
  padding-top: 14px;
  border-top: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.b-lbl { font-size: var(--fs-cap); color: var(--ink-3); }
.b-val { font-size: 21px; font-weight: 700; color: var(--jade); }

.quiz-banner {
  background: var(--surface);
  border: 1px solid rgba(4, 120, 87, 0.24);
  border-radius: var(--r-l);
  padding: 14px 16px;
  box-shadow: var(--shadow-card);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.quiz-left { display: flex; align-items: center; gap: 12px; min-width: 0; }
.quiz-icon {
  width: 40px;
  height: 40px;
  border-radius: 12px;
  background: var(--jade-tint);
  color: var(--jade-ink);
  display: grid;
  place-items: center;
  flex-shrink: 0;
}
.quiz-title { font-weight: 700; font-size: 14px; letter-spacing: -0.015em; }
.quiz-sub { font-size: 12px; color: var(--ink-3); margin-top: 2px; }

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
  padding: 0 13px;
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

.slots-block {
  padding-top: 6px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.slots-lbl {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 12px;
  font-weight: 600;
  color: var(--jade-ink);
}

.slots-row {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
}

.slot-pill {
  padding: 5px 10px;
  border-radius: var(--r-pill);
  background: var(--jade-tint);
  color: var(--jade-ink);
  font-size: 12px;
  font-weight: 600;
  transition: transform var(--t-press) var(--ease-out);
}
.slot-pill:active { transform: scale(0.96); }

.catalog-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 16px;
}

.screen.is-desktop .catalog-grid {
  grid-template-columns: repeat(3, 1fr);
}
</style>
