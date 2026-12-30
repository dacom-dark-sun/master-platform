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

export type CreateAbuseReportRequest = components['schemas']['CreateAbuseReportRequest'];
export type AbuseReportDto = components['schemas']['AbuseReportDto'];
export type AbuseReportListResponse = components['schemas']['AbuseReportListResponse'];
export type ResolveAbuseReportRequest = components['schemas']['ResolveAbuseReportRequest'];
export type ModerateMasterRequest = components['schemas']['ModerateMasterRequest'];
export type ModeratedMasterDto = components['schemas']['ModeratedMasterDto'];
export type AnonymizeUserResponse = components['schemas']['AnonymizeUserResponse'];
export type ApiTokenDto = components['schemas']['ApiTokenDto'];
export type ApiTokenListResponse = components['schemas']['ApiTokenListResponse'];
export type CreateApiTokenRequest = components['schemas']['CreateApiTokenRequest'];
export type CreatedApiTokenResponse = components['schemas']['CreatedApiTokenResponse'];
export type FailedJobDto = components['schemas']['FailedJobDto'];
export type JobsHealthResponse = components['schemas']['JobsHealthResponse'];
export type AuditLogEntryDto = components['schemas']['AuditLogEntryDto'];
export type AuditLogListResponse = components['schemas']['AuditLogListResponse'];
