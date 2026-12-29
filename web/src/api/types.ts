import type { components } from './schema';

export type ApiErrorBody = components['schemas']['ApiErrorBody'];
export type ApiErrorResponse = components['schemas']['ApiErrorResponse'];
export type HealthResponse = components['schemas']['HealthResponse'];
export type AuthUserDto = components['schemas']['AuthUserDto'];
export type ConsentRecordDto = components['schemas']['ConsentRecordDto'];
export type RequestOtpResponse = components['schemas']['RequestOtpResponse'];
export type AuthSessionResponse = components['schemas']['AuthSessionResponse'];
export type AuthMeResponse = components['schemas']['AuthMeResponse'];
export type OAuthStartResponse = components['schemas']['OAuthStartResponse'];

export type MasterProfileDto = components['schemas']['MasterProfileDto'];
export type MasterProfileEnvelope = components['schemas']['MasterProfileEnvelope'];
export type UpsertMasterProfileRequest = components['schemas']['UpsertMasterProfileRequest'];
export type CatalogItemDto = components['schemas']['CatalogItemDto'];
export type UpsertCatalogItemRequest = components['schemas']['UpsertCatalogItemRequest'];
export type UploadedMediaDto = components['schemas']['UploadedMediaDto'];
export type PublicMasterDto = components['schemas']['PublicMasterDto'];
export type PublicStorefrontDto = components['schemas']['PublicStorefrontDto'];
export type QrCodeDto = components['schemas']['QrCodeDto'];
export type CreateQrRequest = components['schemas']['CreateQrRequest'];

export type OrderDto = components['schemas']['OrderDto'];
export type OrderListResponse = components['schemas']['OrderListResponse'];
export type CreateOrderRequest = components['schemas']['CreateOrderRequest'];
export type ConfirmPaymentRequest = components['schemas']['ConfirmPaymentRequest'];
export type NotifyHandoverRequest = components['schemas']['NotifyHandoverRequest'];

export type MasterClientDto = components['schemas']['MasterClientDto'];
export type MasterClientListResponse = components['schemas']['MasterClientListResponse'];
export type BonusEntryDto = components['schemas']['BonusEntryDto'];
export type BonusLedgerListResponse = components['schemas']['BonusLedgerListResponse'];
export type ClientMasterSummaryDto = components['schemas']['ClientMasterSummaryDto'];
export type ClientMasterListResponse = components['schemas']['ClientMasterListResponse'];
export type CreateMasterClientRequest = components['schemas']['CreateMasterClientRequest'];
export type UpdateMasterClientRequest = components['schemas']['UpdateMasterClientRequest'];
export type AdjustBonusRequest = components['schemas']['AdjustBonusRequest'];

export interface NotificationChannelDto {
  channel_type: 'email' | 'telegram' | 'vk' | 'max' | 'web_push' | string;
  is_connected: boolean;
  is_enabled: boolean;
  verified_at?: string | null;
  updated_at?: string | null;
}

export interface NotificationChannelsResponse {
  channels: NotificationChannelDto[];
  vapid_public_key?: string | null;
}

export interface StartBindChannelResponse {
  channel_type: string;
  deep_link: string;
  bot_handle: string;
  expires_at: string;
  sandbox_token?: string | null;
}

export interface ToggleChannelRequest {
  is_enabled: boolean;
}

export interface WebPushSubscribeRequest {
  endpoint: string;
  p256dh: string;
  auth: string;
}

export interface AnnouncementQuotaDto {
  used_this_week: number;
  weekly_limit: number;
  remaining_this_week: number;
}

export interface AnnouncementDto {
  id: string;
  master_id: string;
  title: string;
  body: string;
  target_qr_id?: string | null;
  target_qr_label?: string | null;
  recipients_count: number;
  delivered_count: number;
  created_at: string;
}

export interface MasterAnnouncementListResponse {
  items: AnnouncementDto[];
  next_cursor?: string | null;
  quota: AnnouncementQuotaDto;
}

export interface ClientAnnouncementDto {
  id: string;
  master_id: string;
  master_slug: string;
  master_name: string;
  title: string;
  body: string;
  created_at: string;
}

export interface ClientAnnouncementListResponse {
  items: ClientAnnouncementDto[];
  next_cursor?: string | null;
}

export interface CreateAnnouncementRequest {
  title: string;
  body: string;
  target_qr_id?: string | null;
  idempotency_key?: string | null;
}
