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

export type NotificationChannelDto = components['schemas']['NotificationChannelDto'];
export type NotificationChannelsResponse = components['schemas']['NotificationChannelsResponse'];
export type StartBindChannelResponse = components['schemas']['StartBindChannelResponse'];
export type ToggleChannelRequest = components['schemas']['ToggleChannelRequest'];
export type WebPushSubscribeRequest = components['schemas']['WebPushSubscribeRequest'];
export type AnnouncementQuotaDto = components['schemas']['AnnouncementQuotaDto'];
export type AnnouncementDto = components['schemas']['AnnouncementDto'];
export type MasterAnnouncementListResponse =
  components['schemas']['MasterAnnouncementListResponse'];
export type ClientAnnouncementDto = components['schemas']['ClientAnnouncementDto'];
export type ClientAnnouncementListResponse =
  components['schemas']['ClientAnnouncementListResponse'];
export type CreateAnnouncementRequest = components['schemas']['CreateAnnouncementRequest'];

export interface CreateAbuseReportRequest {
  target_master_id: string;
  announcement_id?: string | null;
  reason: string;
  details: string;
}

export interface AbuseReportDto {
  id: string;
  reporter_user_id: string;
  target_master_id: string;
  target_master_slug: string;
  target_master_name: string;
  target_master_blocked: boolean;
  target_master_broadcasts_blocked: boolean;
  announcement_id?: string | null;
  reason: string;
  details: string;
  status: string;
  resolution_note: string;
  resolved_by_user_id?: string | null;
  created_at: string;
  resolved_at?: string | null;
}

export interface AbuseReportListResponse {
  items: AbuseReportDto[];
  next_cursor?: string | null;
}

export interface ResolveAbuseReportRequest {
  status: 'resolved' | 'dismissed' | string;
  resolution_note?: string;
  block_storefront?: boolean;
  block_broadcasts?: boolean;
}

export interface ModerateMasterRequest {
  is_blocked?: boolean | null;
  is_broadcasts_blocked?: boolean | null;
  note?: string;
}

export interface ModeratedMasterDto {
  master_id: string;
  slug: string;
  display_name: string;
  is_blocked: boolean;
  is_broadcasts_blocked: boolean;
}

export interface AnonymizeUserResponse {
  user_id: string;
  anonymized_clients_count: number;
  anonymized_orders_count: number;
  revoked_sessions_count: number;
  revoked_tokens_count: number;
  completed_at: string;
}

export interface ApiTokenDto {
  id: string;
  name: string;
  prefix: string;
  scopes: string[];
  last_used_at?: string | null;
  revoked_at?: string | null;
  created_at: string;
}

export interface ApiTokenListResponse {
  items: ApiTokenDto[];
  allowed_scopes: string[];
}

export interface CreateApiTokenRequest {
  name: string;
  scopes: string[];
}

export interface CreatedApiTokenResponse {
  token: ApiTokenDto;
  raw_token: string;
}

export interface FailedJobDto {
  id: string;
  job_type: string;
  attempts: number;
  max_attempts: number;
  last_error_code?: string | null;
  updated_at: string;
}

export interface JobsHealthResponse {
  pending: number;
  processing: number;
  done: number;
  failed: number;
  recent_failed: FailedJobDto[];
}

export interface AuditLogEntryDto {
  id: string;
  actor_user_id?: string | null;
  api_token_id?: string | null;
  action: string;
  target_type: string;
  target_id?: string | null;
  outcome: string;
  created_at: string;
}

export interface AuditLogListResponse {
  items: AuditLogEntryDto[];
  next_cursor?: string | null;
}
