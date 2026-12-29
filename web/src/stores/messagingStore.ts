import { defineStore } from 'pinia';
import { ref } from 'vue';
import {
  createMasterAnnouncement,
  listClientAnnouncements,
  listMasterAnnouncements,
  listNotificationChannels,
  resubscribeToMaster,
  startBindNotificationChannel,
  subscribeWebPush,
  toggleNotificationChannel,
  unsubscribeFromMaster,
  type AnnouncementDto,
  type AnnouncementQuotaDto,
  type ClientAnnouncementDto,
  type CreateAnnouncementRequest,
  type NotificationChannelDto,
  type StartBindChannelResponse,
  type WebPushSubscribeRequest,
} from '../api/client';

export const useMessagingStore = defineStore('messaging', () => {
  const channels = ref<NotificationChannelDto[]>([]);
  const vapidPublicKey = ref<string | null>(null);
  const channelsLoaded = ref(false);

  const masterAnnouncements = ref<AnnouncementDto[]>([]);
  const masterNextCursor = ref<string | null>(null);
  const masterLoaded = ref(false);
  const quota = ref<AnnouncementQuotaDto>({
    used_this_week: 0,
    weekly_limit: 2,
    remaining_this_week: 2,
  });

  const clientAnnouncements = ref<ClientAnnouncementDto[]>([]);
  const clientNextCursor = ref<string | null>(null);
  const clientLoaded = ref(false);

  const loading = ref(false);

  async function loadChannels() {
    const res = await listNotificationChannels();
    channels.value = res.channels;
    vapidPublicKey.value = res.vapid_public_key ?? null;
    channelsLoaded.value = true;
  }

  async function startBotBind(
    channel: 'telegram' | 'vk' | 'max'
  ): Promise<StartBindChannelResponse> {
    return startBindNotificationChannel(channel);
  }

  async function setChannelEnabled(channel: string, isEnabled: boolean) {
    const updated = await toggleNotificationChannel(channel, { is_enabled: isEnabled });
    const idx = channels.value.findIndex((c) => c.channel_type === updated.channel_type);
    if (idx >= 0) {
      channels.value[idx] = updated;
    } else {
      channels.value.push(updated);
    }
    return updated;
  }

  async function saveWebPush(payload: WebPushSubscribeRequest) {
    const updated = await subscribeWebPush(payload);
    const idx = channels.value.findIndex((c) => c.channel_type === updated.channel_type);
    if (idx >= 0) {
      channels.value[idx] = updated;
    } else {
      channels.value.push(updated);
    }
    return updated;
  }

  async function loadMasterAnnouncements(append = false) {
    loading.value = true;
    try {
      const cursor = append ? (masterNextCursor.value ?? undefined) : undefined;
      const res = await listMasterAnnouncements(cursor, 20);
      if (append) {
        masterAnnouncements.value = [...masterAnnouncements.value, ...res.items];
      } else {
        masterAnnouncements.value = res.items;
      }
      masterNextCursor.value = res.next_cursor ?? null;
      quota.value = res.quota;
      masterLoaded.value = true;
    } finally {
      loading.value = false;
    }
  }

  async function publishAnnouncement(
    payload: CreateAnnouncementRequest,
    idempotencyKey?: string
  ): Promise<AnnouncementDto> {
    const created = await createMasterAnnouncement(payload, idempotencyKey);
    await loadMasterAnnouncements(false);
    return created;
  }

  async function loadClientAnnouncements(append = false) {
    loading.value = true;
    try {
      const cursor = append ? (clientNextCursor.value ?? undefined) : undefined;
      const res = await listClientAnnouncements(cursor, 20);
      if (append) {
        clientAnnouncements.value = [...clientAnnouncements.value, ...res.items];
      } else {
        clientAnnouncements.value = res.items;
      }
      clientNextCursor.value = res.next_cursor ?? null;
      clientLoaded.value = true;
    } finally {
      loading.value = false;
    }
  }

  async function unsubscribeMaster(masterId: string) {
    await unsubscribeFromMaster(masterId);
    clientAnnouncements.value = clientAnnouncements.value.filter(
      (a) => a.master_id !== masterId
    );
  }

  async function resubscribeMaster(masterId: string) {
    await resubscribeToMaster(masterId);
    await loadClientAnnouncements(false);
  }

  function reset() {
    channels.value = [];
    vapidPublicKey.value = null;
    channelsLoaded.value = false;
    masterAnnouncements.value = [];
    masterNextCursor.value = null;
    masterLoaded.value = false;
    quota.value = { used_this_week: 0, weekly_limit: 2, remaining_this_week: 2 };
    clientAnnouncements.value = [];
    clientNextCursor.value = null;
    clientLoaded.value = false;
    loading.value = false;
  }

  return {
    channels,
    vapidPublicKey,
    channelsLoaded,
    masterAnnouncements,
    masterNextCursor,
    masterLoaded,
    quota,
    clientAnnouncements,
    clientNextCursor,
    clientLoaded,
    loading,
    loadChannels,
    startBotBind,
    setChannelEnabled,
    saveWebPush,
    loadMasterAnnouncements,
    publishAnnouncement,
    loadClientAnnouncements,
    unsubscribeMaster,
    resubscribeMaster,
    reset,
  };
});
