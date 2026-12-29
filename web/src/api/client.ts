import type { ApiErrorResponse, HealthResponse } from './types';

export interface AuthUserDto {
  id: string;
  display_name: string;
  email: string | null;
  email_verified: boolean;
  email_verified_at: string | null;
  role: string;
  created_at: string;
}

export interface ConsentRecordDto {
  id: string;
  consent_type: string;
  document_version: string;
  granted: boolean;
  created_at: string;
}

export interface RequestOtpResponse {
  expires_in_seconds: number;
  sandbox_code?: string;
}

export interface AuthSessionResponse {
  user: AuthUserDto;
  is_new_user: boolean;
}

export interface AuthMeResponse {
  user: AuthUserDto;
  consents: ConsentRecordDto[];
}

export interface OAuthStartResponse {
  provider: string;
  configured: boolean;
  state: string;
  auth_url?: string;
}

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
  granted: boolean
): Promise<ConsentRecordDto> {
  return apiRequest<ConsentRecordDto>('/api/v1/auth/consents', {
    method: 'POST',
    body: JSON.stringify({ consent_type, granted }),
  });
}

export function startOAuth(provider: 'vk' | 'yandex', qrSrc?: string): Promise<OAuthStartResponse> {
  const qs = qrSrc ? `?qr_src=${encodeURIComponent(qrSrc)}` : '';
  return apiRequest<OAuthStartResponse>(`/api/v1/auth/oauth/${provider}/start${qs}`);
}
