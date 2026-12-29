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
        <RouterLink v-if="auth.user" to="/app/client/orders" class="login-link">
          Мои заказы
        </RouterLink>
        <RouterLink v-else to="/login" class="login-link">Войти</RouterLink>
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
            @click="openItemSheet(item)"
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
                <BaseButton variant="primary" size="sm" @click.stop="openItemSheet(item)">
                  Заказать
                </BaseButton>
              </div>
            </div>
          </article>
        </section>
      </template>
    </main>

    <!-- Карточка подробностей позиции и оформления заявки -->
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
          <div class="price-inline">
            <span class="detail-price display-num">{{ formatKopeks(effectivePriceKopeks) }}</span>
            <span v-if="orderForm.bonus_used_points > 0" class="bonus-deduct-pill num">
              −{{ orderForm.bonus_used_points }}&nbsp;б.
            </span>
          </div>
          <StatusBadge :tone="categoryMeta(selectedItem.category).tone" shape="dot">
            {{ categoryMeta(selectedItem.category).label }}
          </StatusBadge>
        </div>

        <p class="detail-prepay">
          {{ formatPrepayBadge(selectedItem.prepay_mode, selectedItem.prepay_value) }}
          <template v-if="selectedItem.duration_label"> · {{ selectedItem.duration_label }}</template>
        </p>

        <p v-if="selectedItem.description" class="detail-desc">{{ selectedItem.description }}</p>

        <!-- Форма оформления заявки для вошедшего пользователя -->
        <form v-if="auth.user" class="order-form" @submit.prevent="submitOrder">
          <div v-if="isPhysicalItem(selectedItem.category)" class="delivery-picker">
            <span class="field-label">Способ получения</span>
            <div class="seg-row">
              <button
                v-if="storefront.master.pickup_enabled"
                type="button"
                class="seg-btn"
                :class="{ 'is-active': orderForm.mode === 'pickup' }"
                @click="selectDeliveryMode('pickup')"
              >
                Самовывоз
              </button>
              <button
                v-if="hasShipping"
                type="button"
                class="seg-btn"
                :class="{ 'is-active': orderForm.mode === 'shipping' }"
                data-testid="order-mode-shipping"
                @click="selectDeliveryMode('shipping')"
              >
                Доставка
              </button>
            </div>

            <div v-if="orderForm.mode === 'pickup'" class="detail-panel">
              <div class="dp-title">Адрес и график самовывоза</div>
              <p class="dp-line">
                {{ storefront.master.pickup_address || 'Адрес уточняется с мастером' }}
              </p>
              <p v-if="storefront.master.pickup_schedule" class="dp-line">
                <strong>График:</strong> {{ storefront.master.pickup_schedule }}
              </p>
              <p v-if="storefront.master.pickup_contact" class="dp-line num">
                <strong>Связь:</strong> {{ storefront.master.pickup_contact }}
              </p>
            </div>

            <div v-else class="shipping-fields">
              <div class="seg-row">
                <button
                  v-if="storefront.master.delivery_cdek_enabled"
                  type="button"
                  class="seg-btn"
                  :class="{ 'is-active': orderForm.carrier === 'cdek' }"
                  data-testid="order-carrier-cdek"
                  @click="orderForm.carrier = 'cdek'"
                >
                  СДЭК
                </button>
                <button
                  v-if="storefront.master.delivery_post_enabled"
                  type="button"
                  class="seg-btn"
                  :class="{ 'is-active': orderForm.carrier === 'post' }"
                  data-testid="order-carrier-post"
                  @click="orderForm.carrier = 'post'"
                >
                  Почта России
                </button>
              </div>
              <p class="shipping-hint">
                Стоимость доставки оплачивается отдельно при получении.
              </p>
              <label class="field">
                <span class="field-label">Адрес доставки или пункта выдачи</span>
                <input
                  v-model.trim="orderForm.delivery_address"
                  data-testid="order-address-input"
                  type="text"
                  required
                  minlength="5"
                  maxlength="500"
                  placeholder="Город, улица, дом или адрес пункта выдачи"
                  class="input"
                />
              </label>
            </div>
          </div>

          <div v-else class="detail-panel">
            <div class="dp-title">Место проведения</div>
            <p class="dp-line">
              {{ storefront.master.pickup_address || 'По договорённости с мастером' }}
              <template v-if="storefront.master.pickup_schedule">
                · {{ storefront.master.pickup_schedule }}
              </template>
            </p>
          </div>

          <div v-if="maxRedeemablePoints > 0" class="bonus-redeem-box">
            <div class="br-head">
              <span class="field-label">Списать бонусные баллы мастера</span>
              <span class="br-avail num">Доступно {{ maxRedeemablePoints }}&nbsp;б.</span>
            </div>
            <input
              v-model.number="orderForm.bonus_used_points"
              type="number"
              min="0"
              :max="maxRedeemablePoints"
              class="input num"
              aria-label="Количество списываемых баллов"
            />
          </div>

          <label class="field">
            <span class="field-label">Комментарий к заказу (необязательно)</span>
            <textarea
              v-model.trim="orderForm.client_comment"
              data-testid="order-comment-input"
              rows="2"
              maxlength="600"
              placeholder="Пожелания по цвету, срокам или удобному времени"
              class="textarea"
            ></textarea>
          </label>

          <div class="field">
            <span class="field-label">Фото-референсы (до 5 файлов, необязательно)</span>
            <label class="ref-upload-btn">
              <input
                type="file"
                accept="image/*"
                class="sr-only"
                :disabled="uploadingRef || orderForm.reference_photos.length >= 5"
                @change="handleReferenceUpload"
              />
              <span>{{ uploadingRef ? 'Загружаем фото...' : 'Прикрепить фото-референс' }}</span>
            </label>
            <div v-if="orderForm.reference_photos.length > 0" class="ref-preview-row">
              <img
                v-for="url in orderForm.reference_photos"
                :key="url"
                :src="url"
                alt="Референс"
                class="ref-preview-img"
              />
            </div>
          </div>

          <p v-if="orderError" class="feedback is-error" role="alert">{{ orderError }}</p>

          <BaseButton
            variant="jade"
            size="md"
            type="submit"
            :disabled="submittingOrder"
            data-testid="order-submit-btn"
          >
            {{ submittingOrder ? 'Оформляем заявку...' : 'Отправить заявку мастеру' }}
          </BaseButton>
        </form>

        <!-- Анонимный просмотр без 152-ФЗ окна: реквизиты получения и переход на вход -->
        <template v-else>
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
      </template>
    </BottomSheet>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue';
import { RouterLink, useRoute, useRouter } from 'vue-router';
import {
  ApiClientError,
  fetchPublicStorefront,
  uploadClientOrderMedia,
  type CatalogItemDto,
  type PublicStorefrontDto,
} from '../../api/client';
import { useQrSource } from '../../composables/useQrSource';
import { useAuthStore } from '../../stores/authStore';
import { useCrmStore } from '../../stores/crmStore';
import { useOrdersStore } from '../../stores/ordersStore';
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
const router = useRouter();
const auth = useAuthStore();
const crm = useCrmStore();
const orders = useOrdersStore();
const { theme, toggleTheme } = useTheme();
const { qrSource, captureFromBrowser } = useQrSource();

const storefront = ref<PublicStorefrontDto | null>(null);
const loading = ref(true);
const notFound = ref(false);
const activeCategory = ref<'all' | ItemCategoryCode>('all');
const selectedItem = ref<CatalogItemDto | null>(null);
const submittingOrder = ref(false);
const uploadingRef = ref(false);
const orderError = ref('');
const orderIdempotencyKey = ref('');
const orderForm = reactive({
  mode: 'pickup' as 'pickup' | 'shipping',
  carrier: 'cdek' as 'cdek' | 'post',
  delivery_address: '',
  client_comment: '',
  reference_photos: [] as string[],
  bonus_used_points: 0,
});

const localMasterBalance = computed(() => {
  const mId = storefront.value?.master.id;
  if (!mId) return 0;
  return crm.myMasters.find((m) => m.master_id === mId)?.bonus_balance ?? 0;
});

const maxRedeemablePoints = computed(() => {
  const m = storefront.value?.master;
  const item = selectedItem.value;
  if (!m || !item || !m.bonus_enabled || localMasterBalance.value <= 0) return 0;
  const maxByPct = Math.floor(((item.price_kopeks / 100) * m.bonus_max_redeem_percent) / 100);
  return Math.max(0, Math.min(localMasterBalance.value, maxByPct));
});

const effectivePriceKopeks = computed(() => {
  const item = selectedItem.value;
  if (!item) return 0;
  const pts = Math.max(0, Math.min(Number(orderForm.bonus_used_points) || 0, maxRedeemablePoints.value));
  return Math.max(0, item.price_kopeks - pts * 100);
});

function generateIdempotencyKey(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return `ord-${crypto.randomUUID()}`;
  }
  return `ord-${Date.now()}-${Math.random().toString(36).slice(2, 12)}`;
}

const hasShipping = computed(() => {
  const m = storefront.value?.master;
  return Boolean(m && (m.delivery_cdek_enabled || m.delivery_post_enabled));
});

function isPhysicalItem(category: string): boolean {
  return category === 'ready' || category === 'custom';
}

function selectDeliveryMode(mode: 'pickup' | 'shipping') {
  orderForm.mode = mode;
  const m = storefront.value?.master;
  if (mode === 'shipping' && m) {
    if (orderForm.carrier === 'cdek' && !m.delivery_cdek_enabled && m.delivery_post_enabled) {
      orderForm.carrier = 'post';
    } else if (orderForm.carrier === 'post' && !m.delivery_post_enabled && m.delivery_cdek_enabled) {
      orderForm.carrier = 'cdek';
    }
  }
}

function openItemSheet(item: CatalogItemDto) {
  orderError.value = '';
  orderIdempotencyKey.value = generateIdempotencyKey();
  const m = storefront.value?.master;
  orderForm.mode = m && !m.pickup_enabled && hasShipping.value ? 'shipping' : 'pickup';
  orderForm.carrier = m?.delivery_cdek_enabled ? 'cdek' : 'post';
  orderForm.delivery_address = '';
  orderForm.client_comment = '';
  orderForm.reference_photos = [];
  orderForm.bonus_used_points = 0;
  selectedItem.value = item;
}

async function handleReferenceUpload(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  if (!file || !storefront.value) return;
  orderError.value = '';
  uploadingRef.value = true;
  try {
    const uploaded = await uploadClientOrderMedia(storefront.value.master.slug, file);
    orderForm.reference_photos.push(uploaded.url);
  } catch (err) {
    orderError.value = err instanceof ApiClientError ? err.message : 'Не удалось загрузить фото';
  } finally {
    uploadingRef.value = false;
    input.value = '';
  }
}

async function submitOrder() {
  if (!selectedItem.value || !storefront.value) return;
  orderError.value = '';
  submittingOrder.value = true;
  try {
    const physical = isPhysicalItem(selectedItem.value.category);
    const deliveryMethod = !physical
      ? 'pickup'
      : orderForm.mode === 'pickup'
        ? 'pickup'
        : orderForm.carrier;
    if (!orderIdempotencyKey.value) {
      orderIdempotencyKey.value = generateIdempotencyKey();
    }
    await orders.submitClientOrder(
      {
        master_slug: storefront.value.master.slug,
        catalog_item_id: selectedItem.value.id,
        delivery_method: deliveryMethod,
        delivery_address: deliveryMethod === 'pickup' ? '' : orderForm.delivery_address,
        client_comment: orderForm.client_comment,
        reference_photos: orderForm.reference_photos,
        bonus_used_points: Math.max(
          0,
          Math.min(Number(orderForm.bonus_used_points) || 0, maxRedeemablePoints.value)
        ),
        source_qr_code: qrSource.value || null,
      },
      orderIdempotencyKey.value
    );
    orderIdempotencyKey.value = '';
    selectedItem.value = null;
    await router.push('/app/client/orders');
  } catch (err) {
    orderError.value = err instanceof ApiClientError ? err.message : 'Не удалось оформить заявку';
  } finally {
    submittingOrder.value = false;
  }
}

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
  if (!auth.initialized) {
    const ok = await auth.loadSession();
    if (ok) void crm.loadMyMasters();
  } else if (auth.user && !crm.myMastersLoaded) {
    void crm.loadMyMasters();
  }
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
  min-height: 44px;
  padding: 0 14px;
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

.price-inline {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 8px;
}

.bonus-deduct-pill {
  padding: 3px 9px;
  border-radius: var(--r-pill);
  background: var(--jade-tint);
  color: var(--jade-ink);
  font-size: 13px;
  font-weight: 700;
}

.bonus-redeem-box {
  padding: 12px 14px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.br-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.br-avail {
  font-size: 12.5px;
  font-weight: 700;
  color: var(--jade-ink);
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

.order-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.delivery-picker,
.shipping-fields {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.seg-row {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
  gap: 8px;
}

.seg-btn {
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface-muted);
  color: var(--ink-2);
  font-size: 13.5px;
  font-weight: 600;
}

.seg-btn.is-active {
  background: var(--primary);
  border-color: var(--primary);
  color: var(--on-primary);
}

.shipping-hint {
  font-size: 12.5px;
  color: var(--ink-3);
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

.input,
.textarea {
  width: 100%;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--surface-muted);
  color: var(--ink);
  font-size: 14.5px;
}

.input {
  min-height: 44px;
  padding: 0 14px;
}

.textarea {
  padding: 12px 14px;
  resize: vertical;
}

.feedback.is-error {
  font-size: 13px;
  font-weight: 600;
  padding: 10px 14px;
  border-radius: var(--r-s);
  background: var(--danger-tint);
  color: var(--danger);
}

.ref-upload-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-s);
  border: 1px dashed var(--border-strong);
  background: var(--surface-muted);
  color: var(--ink-2);
  font-size: 13.5px;
  font-weight: 600;
  cursor: pointer;
  width: fit-content;
}

.ref-preview-row {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.ref-preview-img {
  width: 56px;
  height: 56px;
  border-radius: var(--r-xs);
  object-fit: cover;
  border: 1px solid var(--border);
}

.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
}
</style>
