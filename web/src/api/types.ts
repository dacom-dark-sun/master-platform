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
