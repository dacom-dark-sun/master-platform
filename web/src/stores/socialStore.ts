import { defineStore } from 'pinia';
import { ref } from 'vue';
import {
  cancelMasterSocialPost,
  confirmMasterSocialMedia,
  connectMasterSocialAccount,
  createMasterSocialPost,
  deleteMasterSocialAccount,
  duplicateMasterSocialPost,
  listMasterSocialAccounts,
  listMasterSocialPosts,
  presignMasterSocialMedia,
  retryMasterSocialPost,
  updateMasterSocialPost,
  uploadSocialMediaBlob,
} from '../api/client';
import type {
  ConnectSocialAccountRequest,
  CreateSocialPostRequest,
  SocialAccountDto,
  SocialMediaAssetDto,
  SocialPostDto,
  UpdateSocialPostRequest,
} from '../api/socialTypes';

export const useSocialStore = defineStore('social', () => {
  const accounts = ref<SocialAccountDto[]>([]);
  const externalS3Configured = ref(false);
  const accountsLoaded = ref(false);

  const posts = ref<SocialPostDto[]>([]);
  const nextCursor = ref<string | null>(null);
  const postsLoaded = ref(false);
  const loading = ref(false);

  async function loadAccounts() {
    const res = await listMasterSocialAccounts();
    accounts.value = res.items;
    externalS3Configured.value = res.external_s3_configured;
    accountsLoaded.value = true;
  }

  async function connectAccount(payload: ConnectSocialAccountRequest): Promise<SocialAccountDto> {
    const created = await connectMasterSocialAccount(payload);
    await loadAccounts();
    return created;
  }

  async function removeAccount(id: string) {
    await deleteMasterSocialAccount(id);
    accounts.value = accounts.value.filter((a) => a.id !== id);
  }

  async function uploadMediaFile(
    file: Blob,
    mimeType: string,
    meta?: { width?: number; height?: number; durationSec?: number }
  ): Promise<SocialMediaAssetDto> {
    const presigned = await presignMasterSocialMedia({
      mime_type: mimeType,
      size_bytes: file.size,
      width: meta?.width ?? null,
      height: meta?.height ?? null,
      duration_sec: meta?.durationSec ?? null,
    });
    const uploaded = await uploadSocialMediaBlob(presigned, file, mimeType);
    if (presigned.direct_s3) {
      return confirmMasterSocialMedia(presigned.asset.id, {
        width: meta?.width ?? null,
        height: meta?.height ?? null,
        duration_sec: meta?.durationSec ?? null,
      });
    }
    return uploaded ?? presigned.asset;
  }

  async function loadPosts(append = false) {
    loading.value = true;
    try {
      const cursor = append ? (nextCursor.value ?? undefined) : undefined;
      const res = await listMasterSocialPosts({ cursor, limit: 30 });
      if (append) {
        posts.value = [...posts.value, ...res.items];
      } else {
        posts.value = res.items;
      }
      nextCursor.value = res.next_cursor ?? null;
      postsLoaded.value = true;
    } finally {
      loading.value = false;
    }
  }

  async function createPost(
    payload: CreateSocialPostRequest,
    idempotencyKey?: string
  ): Promise<SocialPostDto> {
    const created = await createMasterSocialPost(payload, idempotencyKey);
    await loadPosts(false);
    return created;
  }

  async function updatePost(id: string, payload: UpdateSocialPostRequest): Promise<SocialPostDto> {
    const updated = await updateMasterSocialPost(id, payload);
    const idx = posts.value.findIndex((p) => p.id === id);
    if (idx >= 0) posts.value[idx] = updated;
    return updated;
  }

  async function cancelPost(id: string): Promise<SocialPostDto> {
    const cancelled = await cancelMasterSocialPost(id);
    const idx = posts.value.findIndex((p) => p.id === id);
    if (idx >= 0) posts.value[idx] = cancelled;
    return cancelled;
  }

  async function duplicatePost(id: string, asDraft = true): Promise<SocialPostDto> {
    const dup = await duplicateMasterSocialPost(id, asDraft);
    await loadPosts(false);
    return dup;
  }

  async function retryPost(id: string): Promise<SocialPostDto> {
    const retried = await retryMasterSocialPost(id);
    const idx = posts.value.findIndex((p) => p.id === id);
    if (idx >= 0) posts.value[idx] = retried;
    return retried;
  }

  function reset() {
    accounts.value = [];
    externalS3Configured.value = false;
    accountsLoaded.value = false;
    posts.value = [];
    nextCursor.value = null;
    postsLoaded.value = false;
    loading.value = false;
  }

  return {
    accounts,
    externalS3Configured,
    accountsLoaded,
    posts,
    nextCursor,
    postsLoaded,
    loading,
    loadAccounts,
    connectAccount,
    removeAccount,
    uploadMediaFile,
    loadPosts,
    createPost,
    updatePost,
    cancelPost,
    duplicatePost,
    retryPost,
    reset,
  };
});
