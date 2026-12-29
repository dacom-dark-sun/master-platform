<template>
  <AppShell title="Витрина" mode="master">
    <div v-if="store.loading && !store.loaded" class="state-card">
      Загружаем витрину...
    </div>

    <!-- Первичная настройка витрины мастера (3-минутный онбординг) -->
    <section v-else-if="!store.profile" class="card onboarding-card">
      <div class="section-head">
        <h1 class="page-title">Создайте личную витрину за&nbsp;3&nbsp;минуты</h1>
        <p class="page-sub">
          Укажите название мастерской и&nbsp;короткий адрес. После сохранения вы&nbsp;сможете сразу добавить изделия, услуги и&nbsp;мастер-классы.
        </p>
      </div>

      <form class="form-grid" @submit.prevent="handleCreateProfile">
        <label class="field">
          <span class="field-label">Название витрины или имя мастера</span>
          <input
            v-model.trim="onboardForm.display_name"
            data-testid="onboard-display-name"
            type="text"
            maxlength="80"
            required
            placeholder="Мастерская Анны Соколовой"
            class="input"
          />
        </label>

        <label class="field">
          <span class="field-label">Короткий адрес витрины</span>
          <div class="slug-input-wrap">
            <span class="slug-prefix">/@</span>
            <input
              v-model.trim="onboardForm.slug"
              data-testid="onboard-slug"
              type="text"
              maxlength="48"
              required
              placeholder="anna-ceramics"
              class="input slug-input"
            />
          </div>
          <span class="field-hint">Латиница, цифры и дефис (от 3 до 48 символов)</span>
        </label>

        <div class="two-cols">
          <label class="field">
            <span class="field-label">Направление</span>
            <input
              v-model.trim="onboardForm.specialty"
              data-testid="onboard-specialty"
              type="text"
              maxlength="120"
              placeholder="Авторская керамика и мастер-классы"
              class="input"
            />
          </label>
          <label class="field">
            <span class="field-label">Город</span>
            <input
              v-model.trim="onboardForm.city"
              data-testid="onboard-city"
              type="text"
              maxlength="80"
              placeholder="Москва"
              class="input"
            />
          </label>
        </div>

        <p v-if="formError" class="feedback is-error" role="alert">{{ formError }}</p>

        <div class="form-actions">
          <BaseButton
            variant="primary"
            size="md"
            type="submit"
            :disabled="saving"
            data-testid="onboard-submit"
          >
            {{ saving ? 'Создаём витрину...' : 'Создать витрину' }}
          </BaseButton>
        </div>
      </form>
    </section>

    <!-- Боевая панель витрины мастера -->
    <template v-else>
      <header class="page-header">
        <div class="ph-copy">
          <h1 class="page-title">{{ store.profile.display_name }}</h1>
          <div class="ph-meta">
            <span class="slug-pill num">/@{{ store.profile.slug }}</span>
            <StatusBadge
              :tone="store.profile.is_published ? 'jade' : 'neutral'"
              :shape="store.profile.is_published ? 'check' : 'dot'"
            >
              {{ store.profile.is_published ? 'Опубликована' : 'Скрыта' }}
            </StatusBadge>
            <StatusBadge
              :tone="store.profile.is_indexed ? 'info' : 'neutral'"
              shape="dot"
            >
              {{ store.profile.is_indexed ? 'Открыта поиску' : 'Скрыта от поиска' }}
            </StatusBadge>
          </div>
        </div>

        <div class="ph-actions">
          <button type="button" class="outline-btn" @click="copyPublicUrl">
            <AppIcon name="copy" :size="15" />
            <span>{{ copied ? 'Скопировано' : 'Ссылка' }}</span>
          </button>
          <a
            :href="`/@${store.profile.slug}`"
            target="_blank"
            rel="noopener"
            class="outline-btn"
            data-testid="open-public-storefront"
          >
            <AppIcon name="link" :size="16" />
            Открыть витрину
          </a>
          <BaseButton
            variant="primary"
            size="md"
            data-testid="add-item-btn"
            @click="openCreateSheet"
          >
            <AppIcon name="plus" :size="16" />
            Добавить позицию
          </BaseButton>
        </div>
      </header>

      <!-- Панель фильтров категорий -->
      <section class="toolbar">
        <div class="filter-chips" role="tablist" aria-label="Фильтр по категориям">
          <button
            type="button"
            role="tab"
            :aria-selected="activeCategory === 'all'"
            class="chip"
            :class="{ 'is-active': activeCategory === 'all' }"
            @click="activeCategory = 'all'"
          >
            Все <span class="chip-count num">{{ store.items.length }}</span>
          </button>
          <button
            v-for="cat in CATEGORY_OPTIONS"
            :key="cat.code"
            type="button"
            role="tab"
            :aria-selected="activeCategory === cat.code"
            class="chip"
            :class="{ 'is-active': activeCategory === cat.code }"
            @click="activeCategory = cat.code"
          >
            {{ cat.label }}
            <span class="chip-count num">{{ countByCategory(cat.code) }}</span>
          </button>
        </div>
      </section>

      <p v-if="pageError" class="feedback is-error" role="alert">{{ pageError }}</p>

      <!-- Пустой каталог -->
      <section v-if="filteredItems.length === 0" class="card empty-card">
        <div class="empty-icon">
          <AppIcon name="grid" :size="24" />
        </div>
        <h2 class="empty-title">
          {{ store.items.length === 0 ? 'На витрине пока нет позиций' : 'В этой категории пока пусто' }}
        </h2>
        <p class="empty-desc">
          Добавьте готовое изделие, работу на&nbsp;заказ, услугу или мастер-класс — карточка сразу отобразится на&nbsp;вашей публичной странице.
        </p>
        <BaseButton variant="primary" size="md" @click="openCreateSheet">
          <AppIcon name="plus" :size="16" />
          Добавить первую позицию
        </BaseButton>
      </section>

      <!-- Сетка позиций витрины -->
      <section v-else class="items-grid">
        <article
          v-for="item in filteredItems"
          :key="item.id"
          class="product-card"
          :class="{ 'is-inactive': !item.is_active }"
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
              <StatusBadge v-if="!item.is_active" tone="neutral" shape="ring">
                Скрыта
              </StatusBadge>
            </div>
          </div>

          <div class="product-body">
            <div class="product-top">
              <h2 class="product-title">{{ item.title }}</h2>
              <p v-if="item.description" class="product-desc">{{ item.description }}</p>
            </div>

            <div class="product-pricing">
              <span class="product-price display-num">{{ formatKopeks(item.price_kopeks) }}</span>
              <span class="prepay-tag num">{{ formatPrepayBadge(item.prepay_mode, item.prepay_value) }}</span>
            </div>

            <p v-if="item.duration_label" class="duration-note">{{ item.duration_label }}</p>

            <div class="product-actions">
              <BaseButton variant="secondary" size="sm" @click="openEditSheet(item)">
                Изменить
              </BaseButton>
              <button
                type="button"
                class="ghost-danger-btn"
                @click="handleDeleteItem(item.id)"
              >
                Удалить
              </button>
            </div>
          </div>
        </article>
      </section>
    </template>

    <!-- Шторка создания / редактирования позиции -->
    <BottomSheet
      :open="sheetOpen"
      :title="editingId ? 'Редактирование позиции' : 'Новая позиция витрины'"
      @close="closeSheet"
    >
      <form class="form-grid" @submit.prevent="handleSaveItem">
        <div class="field">
          <span class="field-label">Категория</span>
          <div class="cat-grid">
            <button
              v-for="cat in CATEGORY_OPTIONS"
              :key="cat.code"
              type="button"
              class="cat-btn"
              :class="{ 'is-selected': itemForm.category === cat.code }"
              @click="itemForm.category = cat.code"
            >
              {{ cat.label }}
            </button>
          </div>
        </div>

        <label class="field">
          <span class="field-label">Название позиции</span>
          <input
            v-model.trim="itemForm.title"
            data-testid="item-title-input"
            type="text"
            maxlength="120"
            required
            placeholder="Кружка из каменной массы, 320 мл"
            class="input"
          />
        </label>

        <div class="two-cols">
          <label class="field">
            <span class="field-label">Цена, ₽</span>
            <input
              v-model.number="itemForm.price_rub"
              data-testid="item-price-input"
              type="number"
              min="0"
              step="1"
              required
              class="input num"
            />
          </label>

          <label class="field">
            <span class="field-label">Срок или длительность</span>
            <input
              v-model.trim="itemForm.duration_label"
              type="text"
              maxlength="60"
              placeholder="В наличии / 2 часа"
              class="input"
            />
          </label>
        </div>

        <div class="two-cols">
          <label class="field">
            <span class="field-label">Режим предоплаты</span>
            <select v-model="itemForm.prepay_mode" class="input">
              <option value="none">Без предоплаты</option>
              <option value="percent">Частичная (%)</option>
              <option value="fixed">Фиксированная (₽)</option>
              <option value="full">100 % предоплата</option>
            </select>
          </label>

          <label v-if="itemForm.prepay_mode === 'percent'" class="field">
            <span class="field-label">Процент предоплаты (1–99 %)</span>
            <input
              v-model.number="itemForm.prepay_percent"
              type="number"
              min="1"
              max="99"
              required
              class="input num"
            />
          </label>

          <label v-else-if="itemForm.prepay_mode === 'fixed'" class="field">
            <span class="field-label">Сумма предоплаты, ₽</span>
            <input
              v-model.number="itemForm.prepay_fixed_rub"
              type="number"
              min="1"
              required
              class="input num"
            />
          </label>
        </div>

        <label class="field">
          <span class="field-label">Описание</span>
          <textarea
            v-model.trim="itemForm.description"
            rows="3"
            maxlength="2000"
            placeholder="Материал, размеры, особенности ухода или программа занятия"
            class="input textarea"
          ></textarea>
        </label>

        <!-- Загрузка фотографий (сжатие <= 300 КБ на сервере) -->
        <div class="field">
          <span class="field-label">Фотографии (до 10 шт., сжимаются автоматически)</span>
          <div class="photo-row">
            <div v-for="(url, idx) in itemForm.photos" :key="url" class="photo-thumb">
              <img :src="url" alt="Превью позиции" />
              <button
                type="button"
                class="thumb-remove"
                aria-label="Удалить фото"
                @click="itemForm.photos.splice(idx, 1)"
              >
                <AppIcon name="close" :size="13" />
              </button>
            </div>
            <label v-if="itemForm.photos.length < 10" class="upload-tile">
              <input
                type="file"
                accept="image/jpeg,image/png,image/webp,image/gif"
                class="sr-only"
                data-testid="item-photo-upload"
                @change="handleFileUpload"
              />
              <AppIcon name="plus" :size="18" />
              <span>{{ uploading ? 'Сжатие...' : 'Фото' }}</span>
            </label>
          </div>
        </div>

        <label class="check-row">
          <input v-model="itemForm.is_active" type="checkbox" class="check-input" />
          <span class="check-text">Показывать позицию на публичной витрине</span>
        </label>

        <p v-if="formError" class="feedback is-error" role="alert">{{ formError }}</p>

        <div class="sheet-actions">
          <BaseButton variant="secondary" size="md" type="button" @click="closeSheet">
            Отмена
          </BaseButton>
          <BaseButton
            variant="primary"
            size="md"
            type="submit"
            :disabled="saving || uploading"
            data-testid="item-save-btn"
          >
            {{ saving ? 'Сохраняем...' : editingId ? 'Сохранить изменения' : 'Добавить на витрину' }}
          </BaseButton>
        </div>
      </form>
    </BottomSheet>
  </AppShell>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue';
import { ApiClientError, type CatalogItemDto } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';
import {
  CATEGORY_OPTIONS,
  categoryMeta,
  formatKopeks,
  formatPrepayBadge,
  useShowcaseStore,
  type ItemCategoryCode,
} from '../../stores/showcaseStore';
import AppIcon from '../../ui/components/AppIcon.vue';
import AppShell from '../../ui/components/AppShell.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import BottomSheet from '../../ui/components/BottomSheet.vue';
import StatusBadge from '../../ui/components/StatusBadge.vue';

const auth = useAuthStore();
const store = useShowcaseStore();

const activeCategory = ref<'all' | ItemCategoryCode>('all');
const sheetOpen = ref(false);
const editingId = ref<string | null>(null);
const saving = ref(false);
const uploading = ref(false);
const copied = ref(false);
const formError = ref('');
const pageError = ref('');

const onboardForm = reactive({
  display_name: '',
  slug: '',
  specialty: '',
  city: '',
});

const itemForm = reactive({
  category: 'ready' as ItemCategoryCode,
  title: '',
  description: '',
  price_rub: 2500,
  prepay_mode: 'none' as 'none' | 'percent' | 'fixed' | 'full',
  prepay_percent: 30,
  prepay_fixed_rub: 1000,
  duration_label: '',
  photos: [] as string[],
  is_active: true,
  sort_order: 0,
});

const filteredItems = computed(() => {
  if (activeCategory.value === 'all') return store.items;
  return store.items.filter((i) => i.category === activeCategory.value);
});

function countByCategory(code: ItemCategoryCode): number {
  return store.items.filter((i) => i.category === code).length;
}

async function handleCreateProfile() {
  formError.value = '';
  saving.value = true;
  try {
    await store.upsertProfile({
      slug: onboardForm.slug,
      display_name: onboardForm.display_name,
      specialty: onboardForm.specialty,
      bio: '',
      city: onboardForm.city,
      is_indexed: true,
      is_published: true,
      payment_note: '',
      kopek_hint_enabled: false,
      pickup_enabled: true,
      pickup_address: '',
      pickup_schedule: '',
      pickup_contact: '',
      delivery_cdek_enabled: true,
      delivery_post_enabled: true,
      bonus_enabled: true,
      bonus_welcome_points: 100,
      bonus_percent: 5,
      bonus_max_redeem_percent: 30,
      require_client_email: false,
    });
  } catch (err) {
    formError.value = err instanceof ApiClientError ? err.message : 'Не удалось создать витрину';
  } finally {
    saving.value = false;
  }
}

function openCreateSheet() {
  editingId.value = null;
  formError.value = '';
  itemForm.category = 'ready';
  itemForm.title = '';
  itemForm.description = '';
  itemForm.price_rub = 2500;
  itemForm.prepay_mode = 'none';
  itemForm.prepay_percent = 30;
  itemForm.prepay_fixed_rub = 1000;
  itemForm.duration_label = '';
  itemForm.photos = [];
  itemForm.is_active = true;
  itemForm.sort_order = 0;
  sheetOpen.value = true;
}

function openEditSheet(item: CatalogItemDto) {
  editingId.value = item.id;
  formError.value = '';
  itemForm.category = (item.category as ItemCategoryCode) || 'ready';
  itemForm.title = item.title;
  itemForm.description = item.description;
  itemForm.price_rub = Math.round(item.price_kopeks / 100);
  itemForm.prepay_mode = item.prepay_mode as 'none' | 'percent' | 'fixed' | 'full';
  itemForm.prepay_percent = item.prepay_mode === 'percent' ? item.prepay_value : 30;
  itemForm.prepay_fixed_rub =
    item.prepay_mode === 'fixed' ? Math.round(item.prepay_value / 100) : 1000;
  itemForm.duration_label = item.duration_label;
  itemForm.photos = [...item.photos];
  itemForm.is_active = item.is_active;
  itemForm.sort_order = item.sort_order;
  sheetOpen.value = true;
}

function closeSheet() {
  sheetOpen.value = false;
}

async function handleFileUpload(ev: Event) {
  const input = ev.target as HTMLInputElement;
  const file = input.files?.[0];
  if (!file) return;
  formError.value = '';
  uploading.value = true;
  try {
    const uploaded = await store.uploadPhoto(file);
    itemForm.photos.push(uploaded.url);
  } catch (err) {
    formError.value = err instanceof ApiClientError ? err.message : 'Не удалось загрузить фото';
  } finally {
    uploading.value = false;
    input.value = '';
  }
}

async function handleSaveItem() {
  formError.value = '';
  saving.value = true;
  try {
    const priceKopeks = Math.max(0, Math.round((Number(itemForm.price_rub) || 0) * 100));
    const prepayValue =
      itemForm.prepay_mode === 'percent'
        ? Math.round(Number(itemForm.prepay_percent) || 0)
        : itemForm.prepay_mode === 'fixed'
          ? Math.round((Number(itemForm.prepay_fixed_rub) || 0) * 100)
          : 0;

    const payload = {
      category: itemForm.category,
      title: itemForm.title,
      description: itemForm.description,
      price_kopeks: priceKopeks,
      prepay_mode: itemForm.prepay_mode,
      prepay_value: prepayValue,
      duration_label: itemForm.duration_label,
      photos: itemForm.photos,
      is_active: itemForm.is_active,
      sort_order: itemForm.sort_order,
    };

    if (editingId.value) {
      await store.updateItem(editingId.value, payload);
    } else {
      await store.createItem(payload);
    }
    sheetOpen.value = false;
  } catch (err) {
    formError.value = err instanceof ApiClientError ? err.message : 'Не удалось сохранить позицию';
  } finally {
    saving.value = false;
  }
}

async function handleDeleteItem(id: string) {
  pageError.value = '';
  try {
    await store.removeItem(id);
  } catch (err) {
    pageError.value = err instanceof ApiClientError ? err.message : 'Не удалось удалить позицию';
  }
}

async function copyPublicUrl() {
  if (!store.profile) return;
  const fullUrl = `${window.location.origin}/@${store.profile.slug}`;
  try {
    await navigator.clipboard.writeText(fullUrl);
    copied.value = true;
    window.setTimeout(() => {
      copied.value = false;
    }, 2000);
  } catch {
    copied.value = false;
  }
}

onMounted(async () => {
  if (!auth.initialized) {
    await auth.loadSession();
  }
  if (auth.user) {
    if (!onboardForm.display_name) {
      onboardForm.display_name = auth.user.display_name;
    }
    await store.loadMasterWorkspace();
  }
});
</script>

<style scoped>
.card,
.state-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 20px;
  box-shadow: var(--shadow-card);
}

.onboarding-card {
  max-width: 640px;
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.page-header {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

@media (min-width: 720px) {
  .page-header {
    flex-direction: row;
    align-items: flex-end;
    justify-content: space-between;
  }
}

.ph-copy {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.page-title {
  font-family: var(--font-display);
  font-size: 24px;
  font-weight: 700;
  line-height: 1.2;
  letter-spacing: -0.025em;
}

.page-sub {
  font-size: 14px;
  color: var(--ink-2);
  line-height: 1.5;
}

.ph-meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}

.slug-pill {
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-2);
  background: var(--surface-muted);
  padding: 4px 10px;
  border-radius: var(--r-pill);
}

.ph-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.outline-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  background: var(--surface);
  border: 1px solid var(--border-strong);
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 600;
  text-decoration: none;
  white-space: nowrap;
}

.toolbar {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.filter-chips {
  display: flex;
  align-items: center;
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

.copy-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 40px;
  padding: 0 12px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 600;
  align-self: flex-start;
  white-space: nowrap;
}

.empty-card {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 12px;
  padding: 28px 24px;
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
  max-width: 46ch;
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

@media (min-width: 1120px) {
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
}

.product-card.is-inactive {
  opacity: 0.72;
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
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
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
  gap: 12px;
  flex: 1;
}

.product-top {
  display: flex;
  flex-direction: column;
  gap: 6px;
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
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.product-pricing {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px;
}

.product-price {
  font-size: 20px;
  font-weight: 700;
  color: var(--ink);
}

.prepay-tag {
  font-size: 12px;
  font-weight: 600;
  color: var(--ink-2);
  background: var(--surface-muted);
  padding: 4px 9px;
  border-radius: var(--r-pill);
}

.duration-note {
  font-size: 12.5px;
  color: var(--ink-3);
}

.product-actions {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin-top: auto;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.ghost-danger-btn {
  min-height: 44px;
  padding: 0 12px;
  border-radius: var(--r-s);
  color: var(--danger);
  font-size: 13px;
  font-weight: 600;
}

.form-grid {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.two-cols {
  display: grid;
  grid-template-columns: 1fr;
  gap: 12px;
}

@media (min-width: 520px) {
  .two-cols {
    grid-template-columns: 1fr 1fr;
  }
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.field-label {
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-2);
}

.field-hint {
  font-size: 12px;
  color: var(--ink-3);
}

.input {
  width: 100%;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface-muted);
  color: var(--ink);
  font-size: 14.5px;
}

.textarea {
  padding: 10px 14px;
  resize: vertical;
}

.slug-input-wrap {
  display: flex;
  align-items: center;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface-muted);
  overflow: hidden;
}

.slug-prefix {
  padding: 0 10px 0 14px;
  font-weight: 700;
  color: var(--ink-3);
}

.slug-input {
  border: none;
  padding-left: 0;
  background: transparent;
}

.cat-grid {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 8px;
}

.cat-btn {
  min-height: 44px;
  padding: 0 12px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
  border: 1px solid var(--border);
  color: var(--ink-2);
  font-size: 13.5px;
  font-weight: 600;
}

.cat-btn.is-selected {
  background: var(--primary);
  border-color: var(--primary);
  color: var(--on-primary);
}

.photo-row {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}

.photo-thumb {
  position: relative;
  width: 76px;
  height: 76px;
  border-radius: var(--r-s);
  overflow: hidden;
  background: var(--surface-muted);
}

.photo-thumb img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.thumb-remove {
  position: absolute;
  top: 4px;
  right: 4px;
  width: 24px;
  height: 24px;
  border-radius: 50%;
  background: rgba(11, 17, 26, 0.78);
  color: #ffffff;
  display: grid;
  place-items: center;
}

.upload-tile {
  width: 76px;
  height: 76px;
  border-radius: var(--r-s);
  border: 1px dashed var(--border-strong);
  background: var(--surface-muted);
  color: var(--ink-2);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}

.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
}

.check-row {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 44px;
  cursor: pointer;
}

.check-input {
  width: 20px;
  height: 20px;
  accent-color: var(--jade);
}

.check-text {
  font-size: 13.5px;
  color: var(--ink-2);
}

.sheet-actions,
.form-actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  padding-top: 4px;
}

.feedback.is-error {
  padding: 10px 12px;
  border-radius: var(--r-s);
  background: var(--danger-tint);
  color: var(--danger);
  font-size: 13px;
}
</style>
