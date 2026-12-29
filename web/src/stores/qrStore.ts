import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import {
  createMasterQrCode,
  deleteMasterQrCode,
  listMasterQrCodes,
  pinMasterQrCode,
  type CreateQrRequest,
  type QrCodeDto,
} from '../api/client';

export const useQrStore = defineStore('qr', () => {
  const qrCodes = ref<QrCodeDto[]>([]);
  const loading = ref(false);
  const loaded = ref(false);

  const pinnedQr = computed(() => qrCodes.value.find((q) => q.is_pinned) ?? qrCodes.value[0] ?? null);

  async function loadQrCodes() {
    qrCodes.value = [];
    loaded.value = false;
    loading.value = true;
    try {
      qrCodes.value = await listMasterQrCodes();
      loaded.value = true;
    } finally {
      loading.value = false;
    }
  }

  async function createQr(payload: CreateQrRequest) {
    const created = await createMasterQrCode(payload);
    if (created.is_pinned) {
      qrCodes.value = [
        created,
        ...qrCodes.value.map((q) => ({ ...q, is_pinned: false })),
      ];
    } else {
      qrCodes.value = [...qrCodes.value, created];
    }
    return created;
  }

  async function pinQr(id: string) {
    const pinned = await pinMasterQrCode(id);
    qrCodes.value = qrCodes.value
      .map((q) => (q.id === pinned.id ? pinned : { ...q, is_pinned: false }))
      .sort((a, b) => Number(b.is_pinned) - Number(a.is_pinned));
    return pinned;
  }

  async function removeQr(id: string) {
    await deleteMasterQrCode(id);
    qrCodes.value = qrCodes.value.filter((q) => q.id !== id);
  }

  function reset() {
    qrCodes.value = [];
    loaded.value = false;
  }

  return {
    qrCodes,
    pinnedQr,
    loading,
    loaded,
    loadQrCodes,
    createQr,
    pinQr,
    removeQr,
    reset,
  };
});
