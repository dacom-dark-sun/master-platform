import type {
  ConnectSocialAccountRequest,
  CreateSocialPostRequest,
  PresignedSocialUploadResponse,
  PresignSocialMediaRequest,
  SocialAccountDto,
  SocialAccountListResponse,
  SocialMediaAssetDto,
  SocialPostDto,
  SocialPostListResponse,
  UpdateSocialPostRequest,
} from './socialTypes';
import type {
  AbuseReportDto,
  AbuseReportListResponse,
  AdjustBonusRequest,
  AnnouncementDto,
  AnonymizeUserResponse,
  ApiErrorResponse,
  ApiTokenDto,
  ApiTokenListResponse,
  AuditLogEntryDto,
  AuditLogListResponse,
  AuthMeResponse,
  AuthSessionResponse,
  AuthUserDto,
  BonusEntryDto,
  BonusLedgerListResponse,
  CatalogItemDto,
  ClientAnnouncementDto,
  ClientAnnouncementListResponse,
  ClientMasterListResponse,
  ClientMasterSummaryDto,
  ConfirmPaymentRequest,
  ConsentRecordDto,
  CreateAbuseReportRequest,
  CreateAnnouncementRequest,
  CreateApiTokenRequest,
  CreatedApiTokenResponse,
  CreateMasterClientRequest,
  CreateOrderRequest,
  CreateQrRequest,
  FailedJobDto,
  HealthResponse,
  JobsHealthResponse,
  MasterAnnouncementListResponse,
  MasterClientDto,
  MasterClientListResponse,
  MasterProfileDto,
  MasterProfileEnvelope,
  ModerateMasterRequest,
  ModeratedMasterDto,
  NotificationChannelDto,
  NotificationChannelsResponse,
  NotifyHandoverRequest,
  OAuthStartResponse,
  OrderDto,
  OrderListResponse,
  PublicStorefrontDto,
  QrCodeDto,
  RequestOtpResponse,
  ResolveAbuseReportRequest,
  StartBindChannelResponse,
  ToggleChannelRequest,
  UpdateMasterClientRequest,
  UploadedMediaDto,
  UpsertCatalogItemRequest,
  UpsertMasterProfileRequest,
  WebPushSubscribeRequest,
} from './types';

export type {
  AbuseReportDto,
  AbuseReportListResponse,
  AdjustBonusRequest,
  AnnouncementDto,
  AnonymizeUserResponse,
  ApiTokenDto,
  ApiTokenListResponse,
  AuditLogEntryDto,
  AuditLogListResponse,
  AuthMeResponse,
  AuthSessionResponse,
  AuthUserDto,
  BonusEntryDto,
  BonusLedgerListResponse,
  CatalogItemDto,
  ClientAnnouncementDto,
  ClientAnnouncementListResponse,
  ClientMasterListResponse,
  ClientMasterSummaryDto,
  ConfirmPaymentRequest,
  ConsentRecordDto,
  CreateAbuseReportRequest,
  CreateAnnouncementRequest,
  CreateApiTokenRequest,
  CreatedApiTokenResponse,
  CreateMasterClientRequest,
  CreateOrderRequest,
  CreateQrRequest,
  FailedJobDto,
  JobsHealthResponse,
  MasterAnnouncementListResponse,
  MasterClientDto,
  MasterClientListResponse,
  MasterProfileDto,
  MasterProfileEnvelope,
  ModerateMasterRequest,
  ModeratedMasterDto,
  NotificationChannelDto,
  NotificationChannelsResponse,
  NotifyHandoverRequest,
  OAuthStartResponse,
  OrderDto,
  OrderListResponse,
  PublicStorefrontDto,
  QrCodeDto,
  RequestOtpResponse,
  ResolveAbuseReportRequest,
  StartBindChannelResponse,
  ToggleChannelRequest,
  WebPushSubscribeRequest,
  UpdateMasterClientRequest,
  UploadedMediaDto,
  UpsertCatalogItemRequest,
  UpsertMasterProfileRequest,
};

export class ApiClientError extends Error {
  readonly code: string;
  readonly status: number;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

export async function apiRequest<T>(path: string, init?: RequestInit): Promise<T> {
  const isFormData = typeof FormData !== 'undefined' && init?.body instanceof FormData;
  const headers = new Headers(init?.headers);
  if (!isFormData && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json');
  }

  const res = await fetch(path, {
    ...init,
    credentials: 'include',
    headers,
  });

  if (!res.ok) {
    let code = 'HTTP_ERROR';
    let message = `Ошибка запроса (${res.status})`;
    try {
      const payload = (await res.json()) as Partial<ApiErrorResponse>;
      if (payload.error?.code) code = payload.error.code;
      if (payload.error?.message) message = payload.error.message;
    } catch {
      // ignore non-json error body
    }
    throw new ApiClientError(res.status, code, message);
  }

  if (res.status === 204) {
    return undefined as T;
  }
  return (await res.json()) as T;
}

export function fetchHealth(): Promise<HealthResponse> {
  return apiRequest<HealthResponse>('/healthz');
}

export function requestEmailOtp(
  email: string,
  purpose: 'login' | 'verify_email' = 'login'
): Promise<RequestOtpResponse> {
  return apiRequest<RequestOtpResponse>('/api/v1/auth/email/request-otp', {
    method: 'POST',
    body: JSON.stringify({ email, purpose }),
  });
}

export function verifyEmailOtp(payload: {
  email: string;
  code: string;
  display_name?: string;
  consent_pdn: boolean;
  consent_marketing: boolean;
  entry_point?: string;
}): Promise<AuthSessionResponse> {
  return apiRequest<AuthSessionResponse>('/api/v1/auth/email/verify-otp', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function confirmEmailOtp(email: string, code: string): Promise<AuthUserDto> {
  return apiRequest<AuthUserDto>('/api/v1/auth/email/confirm', {
    method: 'POST',
    body: JSON.stringify({ email, code }),
  });
}

export function fetchMe(): Promise<AuthMeResponse> {
  return apiRequest<AuthMeResponse>('/api/v1/auth/me');
}

export function logoutSession(): Promise<void> {
  return apiRequest<void>('/api/v1/auth/logout', { method: 'POST' });
}

export function recordConsent(
  consent_type: 'pdn_152fz' | 'marketing_announcements',
  granted: boolean,
  entry_point?: string
): Promise<ConsentRecordDto> {
  return apiRequest<ConsentRecordDto>('/api/v1/auth/consents', {
    method: 'POST',
    body: JSON.stringify({ consent_type, granted, entry_point }),
  });
}

export function startOAuth(
  provider: 'vk' | 'yandex',
  options?: { qrSrc?: string; consentPdn?: boolean; consentMarketing?: boolean }
): Promise<OAuthStartResponse> {
  const params = new URLSearchParams();
  if (options?.qrSrc) params.set('qr_src', options.qrSrc);
  if (options?.consentPdn) params.set('consent_pdn', 'true');
  if (options?.consentMarketing) params.set('consent_marketing', 'true');
  const qs = params.toString();
  return apiRequest<OAuthStartResponse>(
    `/api/v1/auth/oauth/${provider}/start${qs ? `?${qs}` : ''}`
  );
}

// --- E03 Showcase ---

export function fetchMasterProfile(): Promise<MasterProfileEnvelope> {
  return apiRequest<MasterProfileEnvelope>('/api/v1/master/profile');
}

export function saveMasterProfile(
  payload: UpsertMasterProfileRequest
): Promise<MasterProfileDto> {
  return apiRequest<MasterProfileDto>('/api/v1/master/profile', {
    method: 'PUT',
    body: JSON.stringify(payload),
  });
}

export function listMasterCatalogItems(): Promise<CatalogItemDto[]> {
  return apiRequest<CatalogItemDto[]>('/api/v1/master/catalog-items');
}

export function createMasterCatalogItem(
  payload: UpsertCatalogItemRequest
): Promise<CatalogItemDto> {
  return apiRequest<CatalogItemDto>('/api/v1/master/catalog-items', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateMasterCatalogItem(
  id: string,
  payload: UpsertCatalogItemRequest
): Promise<CatalogItemDto> {
  return apiRequest<CatalogItemDto>(`/api/v1/master/catalog-items/${encodeURIComponent(id)}`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  });
}

export function deleteMasterCatalogItem(id: string): Promise<void> {
  return apiRequest<void>(`/api/v1/master/catalog-items/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
}

export function uploadMasterMedia(file: File): Promise<UploadedMediaDto> {
  const fd = new FormData();
  fd.append('file', file);
  return apiRequest<UploadedMediaDto>('/api/v1/master/media', {
    method: 'POST',
    body: fd,
  });
}

export function fetchPublicStorefront(slug: string): Promise<PublicStorefrontDto> {
  return apiRequest<PublicStorefrontDto>(`/api/v1/public/masters/${encodeURIComponent(slug)}`);
}

// --- E04 QR Codes ---

export function listMasterQrCodes(): Promise<QrCodeDto[]> {
  return apiRequest<QrCodeDto[]>('/api/v1/master/qr-codes');
}

export function createMasterQrCode(payload: CreateQrRequest): Promise<QrCodeDto> {
  return apiRequest<QrCodeDto>('/api/v1/master/qr-codes', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function pinMasterQrCode(id: string): Promise<QrCodeDto> {
  return apiRequest<QrCodeDto>(`/api/v1/master/qr-codes/${encodeURIComponent(id)}/pin`, {
    method: 'POST',
  });
}

export function deleteMasterQrCode(id: string): Promise<void> {
  return apiRequest<void>(`/api/v1/master/qr-codes/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
}

export function qrDownloadUrl(id: string, format: 'svg' | 'png' | 'pdf'): string {
  return `/api/v1/master/qr-codes/${encodeURIComponent(id)}/download?format=${format}`;
}

// --- E05 Orders ---

export function createClientOrder(
  payload: CreateOrderRequest,
  idempotencyKey?: string
): Promise<OrderDto> {
  const headers: Record<string, string> = {};
  if (idempotencyKey) {
    headers['Idempotency-Key'] = idempotencyKey;
  }
  return apiRequest<OrderDto>('/api/v1/client/orders', {
    method: 'POST',
    headers,
    body: JSON.stringify(payload),
  });
}

export function listClientOrders(cursor?: string, limit = 20): Promise<OrderListResponse> {
  const params = new URLSearchParams();
  if (cursor) params.set('cursor', cursor);
  params.set('limit', String(limit));
  return apiRequest<OrderListResponse>(`/api/v1/client/orders?${params.toString()}`);
}

export function uploadClientOrderMedia(masterSlug: string, file: File): Promise<UploadedMediaDto> {
  const fd = new FormData();
  fd.append('file', file);
  return apiRequest<UploadedMediaDto>(
    `/api/v1/client/orders/media/${encodeURIComponent(masterSlug)}`,
    {
      method: 'POST',
      body: fd,
    }
  );
}

export function markClientOrderPaid(id: string, receiptUrl?: string): Promise<OrderDto> {
  return apiRequest<OrderDto>(`/api/v1/client/orders/${encodeURIComponent(id)}/mark-paid`, {
    method: 'POST',
    body: JSON.stringify({ receipt_url: receiptUrl ?? null }),
  });
}

export function cancelClientOrder(id: string): Promise<OrderDto> {
  return apiRequest<OrderDto>(`/api/v1/client/orders/${encodeURIComponent(id)}/cancel`, {
    method: 'POST',
  });
}

export function listMasterOrders(options?: {
  status?: string;
  paymentState?: string;
  q?: string;
  cursor?: string;
  limit?: number;
}): Promise<OrderListResponse> {
  const params = new URLSearchParams();
  if (options?.status && options.status !== 'all') params.set('status', options.status);
  if (options?.paymentState && options.paymentState !== 'all') {
    params.set('payment_state', options.paymentState);
  }
  if (options?.q?.trim()) params.set('q', options.q.trim());
  if (options?.cursor) params.set('cursor', options.cursor);
  params.set('limit', String(options?.limit ?? 20));
  return apiRequest<OrderListResponse>(`/api/v1/master/orders?${params.toString()}`);
}

export function confirmMasterOrderPayment(
  id: string,
  payload: ConfirmPaymentRequest
): Promise<OrderDto> {
  return apiRequest<OrderDto>(
    `/api/v1/master/orders/${encodeURIComponent(id)}/confirm-payment`,
    {
      method: 'POST',
      body: JSON.stringify(payload),
    }
  );
}

export function startMasterOrderWork(id: string): Promise<OrderDto> {
  return apiRequest<OrderDto>(`/api/v1/master/orders/${encodeURIComponent(id)}/start-work`, {
    method: 'POST',
  });
}

export function notifyMasterOrderHandover(
  id: string,
  payload: NotifyHandoverRequest
): Promise<OrderDto> {
  return apiRequest<OrderDto>(`/api/v1/master/orders/${encodeURIComponent(id)}/handover`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function completeMasterOrder(id: string): Promise<OrderDto> {
  return apiRequest<OrderDto>(`/api/v1/master/orders/${encodeURIComponent(id)}/complete`, {
    method: 'POST',
  });
}

export function cancelMasterOrder(id: string): Promise<OrderDto> {
  return apiRequest<OrderDto>(`/api/v1/master/orders/${encodeURIComponent(id)}/cancel`, {
    method: 'POST',
  });
}

// --- E06 CRM & Bonuses ---

export function listMasterClients(options?: {
  q?: string;
  sourceQrId?: string;
  cursor?: string;
  limit?: number;
}): Promise<MasterClientListResponse> {
  const params = new URLSearchParams();
  if (options?.q?.trim()) params.set('q', options.q.trim());
  if (options?.sourceQrId) params.set('source_qr_id', options.sourceQrId);
  if (options?.cursor) params.set('cursor', options.cursor);
  params.set('limit', String(options?.limit ?? 20));
  return apiRequest<MasterClientListResponse>(`/api/v1/master/clients?${params.toString()}`);
}

export function createMasterClient(
  payload: CreateMasterClientRequest
): Promise<MasterClientDto> {
  return apiRequest<MasterClientDto>('/api/v1/master/clients', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateMasterClient(
  id: string,
  payload: UpdateMasterClientRequest
): Promise<MasterClientDto> {
  return apiRequest<MasterClientDto>(`/api/v1/master/clients/${encodeURIComponent(id)}`, {
    method: 'PATCH',
    body: JSON.stringify(payload),
  });
}

export function listClientBonuses(
  clientId: string,
  cursor?: string,
  limit = 20
): Promise<BonusLedgerListResponse> {
  const params = new URLSearchParams();
  if (cursor) params.set('cursor', cursor);
  params.set('limit', String(limit));
  return apiRequest<BonusLedgerListResponse>(
    `/api/v1/master/clients/${encodeURIComponent(clientId)}/bonuses?${params.toString()}`
  );
}

export function adjustClientBonuses(
  clientId: string,
  payload: AdjustBonusRequest,
  idempotencyKey: string
): Promise<BonusEntryDto> {
  return apiRequest<BonusEntryDto>(
    `/api/v1/master/clients/${encodeURIComponent(clientId)}/bonuses`,
    {
      method: 'POST',
      headers: { 'Idempotency-Key': idempotencyKey },
      body: JSON.stringify(payload),
    }
  );
}

export function clientsExportUrl(format: 'csv' | 'xlsx'): string {
  return `/api/v1/master/clients/export?format=${format}`;
}

export function listClientMasters(
  cursor?: string,
  limit = 20
): Promise<ClientMasterListResponse> {
  const params = new URLSearchParams();
  if (cursor) params.set('cursor', cursor);
  params.set('limit', String(limit));
  return apiRequest<ClientMasterListResponse>(`/api/v1/client/masters?${params.toString()}`);
}

// --- E07 Notification Channels & Announcements ---

export function listNotificationChannels(): Promise<NotificationChannelsResponse> {
  return apiRequest<NotificationChannelsResponse>('/api/v1/notifications/channels');
}

export function startBindNotificationChannel(
  channel: 'telegram' | 'vk' | 'max'
): Promise<StartBindChannelResponse> {
  return apiRequest<StartBindChannelResponse>(
    `/api/v1/notifications/channels/${encodeURIComponent(channel)}/start-bind`,
    { method: 'POST' }
  );
}

export function toggleNotificationChannel(
  channel: string,
  payload: ToggleChannelRequest
): Promise<NotificationChannelDto> {
  return apiRequest<NotificationChannelDto>(
    `/api/v1/notifications/channels/${encodeURIComponent(channel)}/toggle`,
    {
      method: 'POST',
      body: JSON.stringify(payload),
    }
  );
}

export function subscribeWebPush(
  payload: WebPushSubscribeRequest
): Promise<NotificationChannelDto> {
  return apiRequest<NotificationChannelDto>('/api/v1/notifications/channels/web-push', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function listMasterAnnouncements(
  cursor?: string,
  limit = 20
): Promise<MasterAnnouncementListResponse> {
  const params = new URLSearchParams();
  if (cursor) params.set('cursor', cursor);
  params.set('limit', String(limit));
  return apiRequest<MasterAnnouncementListResponse>(
    `/api/v1/master/announcements?${params.toString()}`
  );
}

export function createMasterAnnouncement(
  payload: CreateAnnouncementRequest,
  idempotencyKey?: string
): Promise<AnnouncementDto> {
  const headers: Record<string, string> = {};
  if (idempotencyKey) headers['Idempotency-Key'] = idempotencyKey;
  return apiRequest<AnnouncementDto>('/api/v1/master/announcements', {
    method: 'POST',
    headers,
    body: JSON.stringify(payload),
  });
}

export function listClientAnnouncements(
  cursor?: string,
  limit = 20
): Promise<ClientAnnouncementListResponse> {
  const params = new URLSearchParams();
  if (cursor) params.set('cursor', cursor);
  params.set('limit', String(limit));
  return apiRequest<ClientAnnouncementListResponse>(
    `/api/v1/client/announcements?${params.toString()}`
  );
}

export function unsubscribeFromMaster(masterId: string): Promise<void> {
  return apiRequest<void>(`/api/v1/client/masters/${encodeURIComponent(masterId)}/unsubscribe`, {
    method: 'POST',
  });
}

export function resubscribeToMaster(masterId: string): Promise<void> {
  return apiRequest<void>(`/api/v1/client/masters/${encodeURIComponent(masterId)}/resubscribe`, {
    method: 'POST',
  });
}

// --- E08 Operator Panel, 152-FZ Deletion & Scoped Agent API ---

export function createAbuseReport(payload: CreateAbuseReportRequest): Promise<AbuseReportDto> {
  return apiRequest<AbuseReportDto>('/api/v1/client/reports', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function selfDeleteAccount(): Promise<AnonymizeUserResponse> {
  return apiRequest<AnonymizeUserResponse>('/api/v1/auth/delete-account', {
    method: 'POST',
  });
}

export function listMasterApiTokens(): Promise<ApiTokenListResponse> {
  return apiRequest<ApiTokenListResponse>('/api/v1/master/api-tokens');
}

export function createMasterApiToken(
  payload: CreateApiTokenRequest
): Promise<CreatedApiTokenResponse> {
  return apiRequest<CreatedApiTokenResponse>('/api/v1/master/api-tokens', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function revokeMasterApiToken(id: string): Promise<void> {
  return apiRequest<void>(`/api/v1/master/api-tokens/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
}

export function adminListReports(options?: {
  status?: string;
  cursor?: string;
  limit?: number;
}): Promise<AbuseReportListResponse> {
  const params = new URLSearchParams();
  if (options?.status && options.status !== 'all') params.set('status', options.status);
  if (options?.cursor) params.set('cursor', options.cursor);
  params.set('limit', String(options?.limit ?? 20));
  return apiRequest<AbuseReportListResponse>(`/api/v1/admin/reports?${params.toString()}`);
}

export function adminResolveReport(
  id: string,
  payload: ResolveAbuseReportRequest
): Promise<AbuseReportDto> {
  return apiRequest<AbuseReportDto>(`/api/v1/admin/reports/${encodeURIComponent(id)}/resolve`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function adminModerateMaster(
  id: string,
  payload: ModerateMasterRequest
): Promise<ModeratedMasterDto> {
  return apiRequest<ModeratedMasterDto>(`/api/v1/admin/masters/${encodeURIComponent(id)}/moderate`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function adminAnonymizeUser(userId: string): Promise<AnonymizeUserResponse> {
  return apiRequest<AnonymizeUserResponse>(
    `/api/v1/admin/users/${encodeURIComponent(userId)}/anonymize`,
    { method: 'POST' }
  );
}

export function adminGetJobsHealth(): Promise<JobsHealthResponse> {
  return apiRequest<JobsHealthResponse>('/api/v1/admin/jobs');
}

export function adminListAuditLog(cursor?: string, limit = 30): Promise<AuditLogListResponse> {
  const params = new URLSearchParams();
  if (cursor) params.set('cursor', cursor);
  params.set('limit', String(limit));
  return apiRequest<AuditLogListResponse>(`/api/v1/admin/audit-log?${params.toString()}`);
}

// --- E10: Мультиканальные анонсы, контент-календарь и кросспостинг ---

export function listMasterSocialAccounts(): Promise<SocialAccountListResponse> {
  return apiRequest<SocialAccountListResponse>('/api/v1/master/social-accounts');
}

export function startInstagramSocialOAuth(): Promise<{
  configured: boolean;
  state: string;
  auth_url?: string | null;
}> {
  return apiRequest('/api/v1/master/social-accounts/instagram/oauth-start');
}

export function connectMasterSocialAccount(
  payload: ConnectSocialAccountRequest
): Promise<SocialAccountDto> {
  return apiRequest<SocialAccountDto>('/api/v1/master/social-accounts', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function deleteMasterSocialAccount(id: string): Promise<void> {
  return apiRequest<void>(`/api/v1/master/social-accounts/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
}

export function presignMasterSocialMedia(
  payload: PresignSocialMediaRequest
): Promise<PresignedSocialUploadResponse> {
  return apiRequest<PresignedSocialUploadResponse>('/api/v1/master/social-media/presign', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function uploadSocialMediaBlob(
  presigned: PresignedSocialUploadResponse,
  file: Blob,
  mimeType: string
): Promise<SocialMediaAssetDto | null> {
  const res = await fetch(presigned.upload_url, {
    method: presigned.upload_method || 'PUT',
    credentials: presigned.direct_s3 ? 'omit' : 'same-origin',
    headers: { 'Content-Type': mimeType },
    body: file,
  });
  if (!res.ok) {
    throw new ApiClientError(res.status, 'UPLOAD_FAILED', 'Не удалось загрузить медиафайл в буфер');
  }
  if (!presigned.direct_s3) {
    return (await res.json()) as SocialMediaAssetDto;
  }
  return null;
}

export function confirmMasterSocialMedia(
  id: string,
  meta: { width?: number | null; height?: number | null; duration_sec?: number | null }
): Promise<SocialMediaAssetDto> {
  return apiRequest<SocialMediaAssetDto>(
    `/api/v1/master/social-media/${encodeURIComponent(id)}/confirm`,
    {
      method: 'POST',
      body: JSON.stringify(meta),
    }
  );
}

export function listMasterSocialPosts(options?: {
  from?: string;
  to?: string;
  cursor?: string;
  limit?: number;
}): Promise<SocialPostListResponse> {
  const params = new URLSearchParams();
  if (options?.from) params.set('from', options.from);
  if (options?.to) params.set('to', options.to);
  if (options?.cursor) params.set('cursor', options.cursor);
  params.set('limit', String(options?.limit ?? 30));
  return apiRequest<SocialPostListResponse>(`/api/v1/master/social-posts?${params.toString()}`);
}

export function createMasterSocialPost(
  payload: CreateSocialPostRequest,
  idempotencyKey?: string
): Promise<SocialPostDto> {
  return apiRequest<SocialPostDto>('/api/v1/master/social-posts', {
    method: 'POST',
    headers: idempotencyKey ? { 'Idempotency-Key': idempotencyKey } : undefined,
    body: JSON.stringify(payload),
  });
}

export function updateMasterSocialPost(
  id: string,
  payload: UpdateSocialPostRequest
): Promise<SocialPostDto> {
  return apiRequest<SocialPostDto>(`/api/v1/master/social-posts/${encodeURIComponent(id)}`, {
    method: 'PATCH',
    body: JSON.stringify(payload),
  });
}

export function cancelMasterSocialPost(id: string): Promise<SocialPostDto> {
  return apiRequest<SocialPostDto>(`/api/v1/master/social-posts/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
}

export function duplicateMasterSocialPost(id: string, asDraft = true): Promise<SocialPostDto> {
  return apiRequest<SocialPostDto>(
    `/api/v1/master/social-posts/${encodeURIComponent(id)}/duplicate`,
    {
      method: 'POST',
      body: JSON.stringify({ as_draft: asDraft }),
    }
  );
}

export function retryMasterSocialPost(id: string): Promise<SocialPostDto> {
  return apiRequest<SocialPostDto>(`/api/v1/master/social-posts/${encodeURIComponent(id)}/retry`, {
    method: 'POST',
  });
}
