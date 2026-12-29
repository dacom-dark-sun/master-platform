import { defineStore } from 'pinia';
import { ref } from 'vue';
import {
  createMasterCatalogItem,
  deleteMasterCatalogItem,
  fetchMasterProfile,
  listMasterCatalogItems,
  saveMasterProfile,
  updateMasterCatalogItem,
  uploadMasterMedia,
  type CatalogItemDto,
  type MasterProfileDto,
  type UpsertCatalogItemRequest,
  type UpsertMasterProfileRequest,
} from '../api/client';

export type ItemCategoryCode = 'ready' | 'custom' | 'service' | 'workshop';

export const CATEGORY_OPTIONS: Array<{
  code: ItemCategoryCode;
  label: string;
  tone: 'jade' | 'info' | 'warn' | 'cyan';
}> = [
  { code: 'ready', label: 'В наличии', tone: 'jade' },
  { code: 'custom', label: 'На заказ', tone: 'info' },
  { code: 'service', label: 'Услуги и практики', tone: 'warn' },
  { code: 'workshop', label: 'Обучение', tone: 'cyan' },
];

export function formatKopeks(kopeks: number): string {
  const rub = Math.floor(kopeks / 100);
  const rem = Math.abs(kopeks % 100);
  const formatted = new Intl.NumberFormat('ru-RU').format(rub);
  if (rem === 0) return `${formatted}\u00A0₽`;
  return `${formatted},${String(rem).padStart(2, '0')}\u00A0₽`;
}

export function formatPrepayBadge(mode: string, value: number): string {
  if (mode === 'full') return '100 % предоплата';
  if (mode === 'percent') return `Предоплата ${value} %`;
  if (mode === 'fixed') return `Предоплата ${formatKopeks(value)}`;
  return 'Без предоплаты';
}

export function categoryMeta(code: string) {
  return (
    CATEGORY_OPTIONS.find((c) => c.code === code) ?? {
      code: 'ready' as const,
      label: 'В наличии',
      tone: 'jade' as const,
    }
  );
}

export const useShowcaseStore = defineStore('showcase', () => {
  const profile = ref<MasterProfileDto | null>(null);
  const items = ref<CatalogItemDto[]>([]);
  const loading = ref(false);
  const loaded = ref(false);

  async function loadMasterWorkspace() {
    loading.value = true;
    try {
      const env = await fetchMasterProfile();
      profile.value = env.profile ?? null;
      if (profile.value) {
        items.value = await listMasterCatalogItems();
      } else {
        items.value = [];
      }
      loaded.value = true;
    } finally {
      loading.value = false;
    }
  }

  async function upsertProfile(payload: UpsertMasterProfileRequest) {
    const saved = await saveMasterProfile(payload);
    profile.value = saved;
    if (!loaded.value) {
      items.value = await listMasterCatalogItems();
      loaded.value = true;
    }
    return saved;
  }

  async function createItem(payload: UpsertCatalogItemRequest) {
    const created = await createMasterCatalogItem(payload);
    items.value = [created, ...items.value];
    return created;
  }

  async function updateItem(id: string, payload: UpsertCatalogItemRequest) {
    const updated = await updateMasterCatalogItem(id, payload);
    items.value = items.value.map((i) => (i.id === id ? updated : i));
    return updated;
  }

  async function removeItem(id: string) {
    await deleteMasterCatalogItem(id);
    items.value = items.value.filter((i) => i.id !== id);
  }

  async function uploadPhoto(file: File) {
    return uploadMasterMedia(file);
  }

  function reset() {
    profile.value = null;
    items.value = [];
    loaded.value = false;
  }

  return {
    profile,
    items,
    loading,
    loaded,
    loadMasterWorkspace,
    upsertProfile,
    createItem,
    updateItem,
    removeItem,
    uploadPhoto,
    reset,
  };
});
