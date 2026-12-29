<template>
  <div class="storefront-page">
    <header class="top-bar">
      <RouterLink to="/" class="brand">
        <span class="brand-mark" aria-hidden="true">
          <AppIcon name="store" :size="17" />
        </span>
        <span class="brand-name">Платформа мастеров</span>
      </RouterLink>
      <div class="top-actions">
        <RouterLink to="/login" class="login-link">Войти</RouterLink>
        <button
          type="button"
          class="theme-btn"
          :aria-label="theme === 'light' ? 'Включить тёмную тему' : 'Включить светлую тему'"
          @click="toggleTheme"
        >
          <AppIcon :name="theme === 'light' ? 'moon' : 'sun'" :size="16" />
          <span class="theme-label">{{ theme === 'light' ? 'Тёмная' : 'Светлая' }}</span>
        </button>
      </div>
    </header>

    <main class="container">
      <div v-if="loading" class="state-card">Загружаем витрину мастера...</div>

      <section v-else-if="notFound || !storefront" class="state-card not-found">
        <h1 class="hero-title">Витрина не найдена</h1>
        <p class="hero-bio">
          Проверьте адрес страницы или перейдите на&nbsp;главную, чтобы создать свою витрину.
        </p>
        <RouterLink to="/" class="back-btn">На главную</RouterLink>
      </section>

      <template v-else>
        <!-- Шапка мастера (анонимный просмотр без 152-ФЗ окна) -->
        <section class="master-hero">
          <div class="hero-row">
            <div class="master-avatar" aria-hidden="true">
              <img
                v-if="storefront.master.avatar_url"
                :src="storefront.master.avatar_url"
                :alt="storefront.master.display_name"
              />
              <span v-else>{{ masterInitials }}</span>
            </div>
            <div class="hero-copy">
              <h1 class="hero-title">{{ storefront.master.display_name }}</h1>
              <p v-if="storefront.master.specialty || storefront.master.city" class="hero-spec">
                <span>{{ storefront.master.specialty }}</span>
                <span v-if="storefront.master.specialty && storefront.master.city"> · </span>
                <span>{{ storefront.master.city }}</span>
              </p>
            </div>
          </div>

          <p v-if="storefront.master.bio" class="hero-bio">{{ storefront.master.bio }}</p>

          <div class="hero-pills">
            <span v-if="storefront.master.bonus_enabled" class="bonus-pill num">
              <AppIcon name="gift" :size="15" />
              Бонусные баллы мастера:
              <template v-if="storefront.master.bonus_welcome_points > 0">
                +{{ storefront.master.bonus_welcome_points }}&nbsp;б. при входе
              </template>
              <template v-if="storefront.master.bonus_welcome_points > 0 && storefront.master.bonus_percent > 0">
                ·
              </template>
              <template v-if="storefront.master.bonus_percent > 0">
                {{ storefront.master.bonus_percent }}&nbsp;% с покупки
              </template>
            </span>

            <span v-if="storefront.master.pickup_enabled" class="info-pill">
              Самовывоз{{ storefront.master.pickup_address ? `: ${storefront.master.pickup_address}` : '' }}
            </span>

            <span v-if="deliveryLabel" class="info-pill">
              {{ deliveryLabel }} (оплачивается отдельно при получении)
            </span>
          </div>
        </section>

        <!-- Фильтр по 4 категориям -->
        <div v-if="storefront.items.length > 0" class="filter-chips" role="tablist">
          <button
            type="button"
            role="tab"
            :aria-selected="activeCategory === 'all'"
            class="chip"
            :class="{ 'is-active': activeCategory === 'all' }"
            @click="activeCategory = 'all'"
          >
            Все <span class="chip-count num">{{ storefront.items.length }}</span>
          </button>
          <button
            v-for="cat in availableCategories"
            :key="cat.code"
            type="button"
            role="tab"
            :aria-selected="activeCategory === cat.code"
            class="chip"
            :class="{ 'is-active': activeCategory === cat.code }"
            @click="activeCategory = cat.code"
          >
            {{ cat.label }}
          </button>
        </div>

        <!-- Сетка позиций витрины -->
        <section v-if="filteredItems.length === 0" class="state-card">
          Мастер ещё наполняет каталог витрины.
        </section>

        <section v-else class="items-grid">
          <article
            v-for="item in filteredItems"
            :key="item.id"
            class="product-card"
            @click="selectedItem = item"
          >
            <div class="product-media">
              <img
                v-if="item.photos.length > 0"
                :src="item.photos[0]"
                :alt="item.title"
                class="product-img"
                loading="lazy"
              />
              <div v-else class="product-placeholder" aria-hidden="true">
                <AppIcon name="box" :size="28" />
              </div>
              <div class="media-badges">
                <StatusBadge :tone="categoryMeta(item.category).tone" shape="dot">
                  {{ categoryMeta(item.category).label }}
                </StatusBadge>
              </div>
            </div>

            <div class="product-body">
              <h2 class="product-title">{{ item.title }}</h2>
              <p v-if="item.description" class="product-desc">{{ item.description }}</p>

              <div class="product-footer">
                <div class="price-block">
                  <span class="product-price display-num">{{ formatKopeks(item.price_kopeks) }}</span>
                  <span class="prepay-note num">{{ formatPrepayBadge(item.prepay_mode, item.prepay_value) }}</span>
                </div>
                <BaseButton variant="primary" size="sm" @click.stop="selectedItem = item">
                  Подробнее
                </BaseButton>
              </div>
            </div>
          </article>
        </section>
      </template>
    </main>

    <!-- Карточка подробностей позиции -->
    <BottomSheet
      :open="selectedItem !== null"
      :title="selectedItem?.title ?? ''"
      @close="selectedItem = null"
    >
      <template v-if="selectedItem && storefront">
        <div v-if="selectedItem.photos.length > 0" class="detail-gallery">
          <img
            v-for="url in selectedItem.photos"
            :key="url"
            :src="url"
            :alt="selectedItem.title"
            class="detail-img"
          />
        </div>

        <div class="detail-pricing">
          <span class="detail-price display-num">{{ formatKopeks(selectedItem.price_kopeks) }}</span>
          <StatusBadge :tone="categoryMeta(selectedItem.category).tone" shape="dot">
            {{ categoryMeta(selectedItem.category).label }}
          </StatusBadge>
        </div>

        <p class="detail-prepay">
          {{ formatPrepayBadge(selectedItem.prepay_mode, selectedItem.prepay_value) }}
          <template v-if="selectedItem.duration_label"> · {{ selectedItem.duration_label }}</template>
        </p>

        <p v-if="selectedItem.description" class="detail-desc">{{ selectedItem.description }}</p>

        <div class="detail-panel">
          <div class="dp-title">Получение и прямая оплата</div>
          <p v-if="storefront.master.pickup_enabled" class="dp-line">
            <strong>Самовывоз:</strong>
            {{ storefront.master.pickup_address || 'по договорённости с мастером' }}
            <template v-if="storefront.master.pickup_schedule">
              ({{ storefront.master.pickup_schedule }})
            </template>
            <template v-if="storefront.master.pickup_contact">
              · {{ storefront.master.pickup_contact }}
            </template>
          </p>
          <p v-if="deliveryLabel" class="dp-line">
            <strong>Доставка:</strong> {{ deliveryLabel }} — оплачивается отдельно при получении.
          </p>
          <p class="dp-line">
            Оплата поступает напрямую мастеру без комиссии платформы.
          </p>
        </div>

        <RouterLink to="/login" class="order-cta">
          Войти для оформления заявки
          <AppIcon name="arrow-right" :size="16" />
        </RouterLink>
      </template>
    </BottomSheet>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { RouterLink, useRoute } from 'vue-router';
import {
  fetchPublicStorefront,
  type CatalogItemDto,
  type PublicStorefrontDto,
} from '../../api/client';
import { useQrSource } from '../../composables/useQrSource';
import {
  CATEGORY_OPTIONS,
  categoryMeta,
  formatKopeks,
  formatPrepayBadge,
  type ItemCategoryCode,
} from '../../stores/showcaseStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import BottomSheet from '../../ui/components/BottomSheet.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';
import { useTheme } from '../../ui/theme';

const route = useRoute();
const { theme, toggleTheme } = useTheme();
const { captureFromBrowser } = useQrSource();

const storefront = ref<PublicStorefrontDto | null>(null);
const loading = ref(true);
const notFound = ref(false);
const activeCategory = ref<'all' | ItemCategoryCode>('all');
const selectedItem = ref<CatalogItemDto | null>(null);

const masterInitials = computed(() => {
  const name = storefront.value?.master.display_name?.trim() ?? 'М';
  const parts = name.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  return name.slice(0, 2).toUpperCase();
});

const deliveryLabel = computed(() => {
  const m = storefront.value?.master;
  if (!m) return '';
  const list: string[] = [];
  if (m.delivery_cdek_enabled) list.push('СДЭК');
  if (m.delivery_post_enabled) list.push('Почта России');
  return list.join(' и ');
});

const availableCategories = computed(() => {
  if (!storefront.value) return [];
  const present = new Set(storefront.value.items.map((i) => i.category));
  return CATEGORY_OPTIONS.filter((c) => present.has(c.code));
});

const filteredItems = computed(() => {
  if (!storefront.value) return [];
  if (activeCategory.value === 'all') return storefront.value.items;
  return storefront.value.items.filter((i) => i.category === activeCategory.value);
});

function readServerInitialState(expectedSlug: string): PublicStorefrontDto | null {
  const el = document.getElementById('mp-initial-state');
  if (!el?.textContent) return null;
  try {
    const parsed = JSON.parse(el.textContent) as PublicStorefrontDto;
    if (parsed?.master?.slug === expectedSlug.toLowerCase()) {
      return parsed;
    }
  } catch {
    // ignore malformed script tag
  }
  return null;
}

onMounted(async () => {
  captureFromBrowser();
  const rawSlug = String(route.params.slug ?? '').trim();
  const hydrated = readServerInitialState(rawSlug);
  if (hydrated) {
    storefront.value = hydrated;
    loading.value = false;
    return;
  }
  try {
    storefront.value = await fetchPublicStorefront(rawSlug);
  } catch {
    notFound.value = true;
  } finally {
    loading.value = false;
  }
});
</script>

<style scoped>
.storefront-page {
  min-height: 100vh;
  display: flex;
  flex-direction: column;
}

.top-bar {
  max-width: 1120px;
  width: 100%;
  margin: 0 auto;
  padding: 16px 16px 10px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.brand {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  text-decoration: none;
  color: var(--ink);
}

.brand-mark {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: var(--primary);
  color: var(--on-primary);
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.brand-name {
  font-family: var(--font-display);
  font-size: 15px;
  font-weight: 700;
  letter-spacing: -0.02em;
  white-space: nowrap;
}

.top-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.login-link {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  background: var(--primary);
  color: var(--on-primary);
  font-size: 13.5px;
  font-weight: 600;
  text-decoration: none;
}

.theme-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 44px;
  min-width: 44px;
  padding: 0 12px;
  border-radius: var(--r-s);
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 600;
}

.theme-label {
  display: none;
}

@media (min-width: 480px) {
  .theme-label {
    display: inline;
  }
}

.container {
  max-width: 1120px;
  width: 100%;
  margin: 0 auto;
  padding: 12px 16px 56px;
  display: flex;
  flex-direction: column;
  gap: 20px;
}

.state-card,
.master-hero {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 20px;
  box-shadow: var(--shadow-card);
}

.master-hero {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.hero-row {
  display: flex;
  align-items: center;
  gap: 14px;
}

.master-avatar {
  width: 60px;
  height: 60px;
  border-radius: 18px;
  background: var(--primary);
  color: var(--on-primary);
  font-family: var(--font-display);
  font-size: 20px;
  font-weight: 700;
  overflow: hidden;
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.master-avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.hero-copy {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.hero-title {
  font-family: var(--font-display);
  font-size: 24px;
  font-weight: 700;
  line-height: 1.2;
  letter-spacing: -0.025em;
}

.hero-spec {
  font-size: 14px;
  color: var(--ink-2);
}

.hero-bio {
  font-size: 14.5px;
  color: var(--ink-2);
  line-height: 1.55;
  max-width: 72ch;
}

.hero-pills {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.bonus-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 7px 12px;
  border-radius: var(--r-pill);
  background: var(--jade-tint);
  color: var(--jade-ink);
  font-size: 13px;
  font-weight: 600;
}

.info-pill {
  display: inline-flex;
  align-items: center;
  padding: 7px 12px;
  border-radius: var(--r-pill);
  background: var(--surface-muted);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 500;
}

.filter-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 38px;
  padding: 0 12px;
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

.chip-count {
  font-size: 12px;
  opacity: 0.78;
}

.items-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 16px;
}

@media (min-width: 680px) {
  .items-grid {
    grid-template-columns: repeat(2, 1fr);
  }
}

@media (min-width: 1040px) {
  .items-grid {
    grid-template-columns: repeat(3, 1fr);
  }
}

.product-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  box-shadow: var(--shadow-card);
  overflow: hidden;
  display: flex;
  flex-direction: column;
  cursor: pointer;
}

.product-media {
  position: relative;
  aspect-ratio: 4 / 3;
  flex-shrink: 0;
  background: var(--surface-muted);
  overflow: hidden;
}

.product-img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.product-placeholder {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  display: grid;
  place-items: center;
  color: var(--ink-3);
}

.media-badges {
  position: absolute;
  top: 12px;
  left: 12px;
}

.media-badges :deep(.status-badge) {
  background: var(--surface);
  border: 1px solid var(--border);
  box-shadow: 0 2px 8px rgba(8, 11, 16, 0.16);
}

.product-body {
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  flex: 1;
}

.product-title {
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 700;
  line-height: 1.28;
}

.product-desc {
  font-size: 13.5px;
  color: var(--ink-2);
  line-height: 1.45;
  flex: 1;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.product-footer {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 12px;
  padding-top: 8px;
}

.price-block {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.product-price {
  font-size: 20px;
  font-weight: 700;
}

.prepay-note {
  font-size: 12px;
  color: var(--ink-3);
  font-weight: 600;
}

.detail-gallery {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
  gap: 8px;
}

.detail-img {
  width: 100%;
  aspect-ratio: 4 / 3;
  object-fit: cover;
  border-radius: var(--r-m);
}

.detail-pricing {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.detail-price {
  font-size: 26px;
  font-weight: 700;
}

.detail-prepay {
  font-size: 13.5px;
  color: var(--ink-2);
  font-weight: 600;
}

.detail-desc {
  font-size: 14.5px;
  color: var(--ink);
  line-height: 1.55;
}

.detail-panel {
  padding: 14px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.dp-title {
  font-family: var(--font-display);
  font-size: 14px;
  font-weight: 700;
}

.dp-line {
  font-size: 13.5px;
  color: var(--ink-2);
  line-height: 1.45;
}

.order-cta,
.back-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  min-height: 46px;
  padding: 0 18px;
  border-radius: var(--r-s);
  background: var(--jade);
  color: var(--on-jade);
  font-size: 14.5px;
  font-weight: 600;
  text-decoration: none;
}

.not-found {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 12px;
}
</style>
