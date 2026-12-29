import { defineStore } from 'pinia';
import { ref } from 'vue';
import {
  adjustClientBonuses,
  createMasterClient,
  listClientBonuses,
  listClientMasters,
  listMasterClients,
  updateMasterClient,
  type AdjustBonusRequest,
  type BonusEntryDto,
  type ClientMasterSummaryDto,
  type CreateMasterClientRequest,
  type MasterClientDto,
  type UpdateMasterClientRequest,
} from '../api/client';

export const useCrmStore = defineStore('crm', () => {
  const clients = ref<MasterClientDto[]>([]);
  const nextCursor = ref<string | null>(null);
  const loading = ref(false);
  const loaded = ref(false);

  const ledgerEntries = ref<BonusEntryDto[]>([]);
  const ledgerLoading = ref(false);

  const myMasters = ref<ClientMasterSummaryDto[]>([]);
  const myMastersNextCursor = ref<string | null>(null);
  const myMastersLoading = ref(false);
  const myMastersLoaded = ref(false);

  async function loadMasterClients(options?: {
    q?: string;
    sourceQrId?: string;
    append?: boolean;
  }) {
    loading.value = true;
    try {
      const page = await listMasterClients({
        q: options?.q,
        sourceQrId: options?.sourceQrId,
        cursor: options?.append ? (nextCursor.value ?? undefined) : undefined,
        limit: 20,
      });
      clients.value = options?.append ? [...clients.value, ...page.items] : page.items;
      nextCursor.value = page.next_cursor ?? null;
      loaded.value = true;
    } finally {
      loading.value = false;
    }
  }

  async function addClient(payload: CreateMasterClientRequest) {
    const created = await createMasterClient(payload);
    clients.value = [created, ...clients.value];
    return created;
  }

  async function saveClient(id: string, payload: UpdateMasterClientRequest) {
    const updated = await updateMasterClient(id, payload);
    clients.value = clients.value.map((c) => (c.id === id ? updated : c));
    return updated;
  }

  async function loadBonusLedger(clientId: string) {
    ledgerLoading.value = true;
    try {
      const page = await listClientBonuses(clientId, undefined, 25);
      ledgerEntries.value = page.items;
    } finally {
      ledgerLoading.value = false;
    }
  }

  async function submitBonusAdjust(
    clientId: string,
    payload: AdjustBonusRequest,
    idempotencyKey: string
  ) {
    const entry = await adjustClientBonuses(clientId, payload, idempotencyKey);
    ledgerEntries.value = [entry, ...ledgerEntries.value];
    clients.value = clients.value.map((c) =>
      c.id === clientId ? { ...c, bonus_balance: entry.balance_after } : c
    );
    return entry;
  }

  async function loadMyMasters(append = false) {
    myMastersLoading.value = true;
    try {
      const page = await listClientMasters(
        append ? (myMastersNextCursor.value ?? undefined) : undefined,
        20
      );
      myMasters.value = append ? [...myMasters.value, ...page.items] : page.items;
      myMastersNextCursor.value = page.next_cursor ?? null;
      myMastersLoaded.value = true;
    } finally {
      myMastersLoading.value = false;
    }
  }

  function reset() {
    clients.value = [];
    nextCursor.value = null;
    loaded.value = false;
    ledgerEntries.value = [];
    myMasters.value = [];
    myMastersNextCursor.value = null;
    myMastersLoaded.value = false;
  }

  return {
    clients,
    nextCursor,
    loading,
    loaded,
    ledgerEntries,
    ledgerLoading,
    myMasters,
    myMastersNextCursor,
    myMastersLoading,
    myMastersLoaded,
    loadMasterClients,
    addClient,
    saveClient,
    loadBonusLedger,
    submitBonusAdjust,
    loadMyMasters,
    reset,
  };
});
