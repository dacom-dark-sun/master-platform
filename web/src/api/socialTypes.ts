export type SocialPlatformType = 'telegram_channel' | 'telegram_stories' | 'vk_group' | 'instagram';
export type SocialPostKindType = 'post' | 'story' | 'reel';

export interface SocialAccountDto {
  id: string;
  platform: SocialPlatformType | string;
  display_name: string;
  external_id: string;
  has_secondary_token: boolean;
  token_expires_at?: string | null;
  is_active: boolean;
  created_at: string;
}

export interface SocialAccountListResponse {
  items: SocialAccountDto[];
  external_s3_configured: boolean;
}

export interface ConnectSocialAccountRequest {
  platform: SocialPlatformType;
  display_name: string;
  external_id: string;
  access_token?: string;
  refresh_token?: string | null;
  secondary_token?: string | null;
  token_expires_at?: string | null;
}

export interface SocialMediaAssetDto {
  id: string;
  public_url: string;
  mime_type: string;
  media_kind: 'image' | 'video' | string;
  size_bytes: number;
  width?: number | null;
  height?: number | null;
  duration_sec?: number | null;
  is_uploaded: boolean;
  expires_at: string;
  deleted_at?: string | null;
}

export interface PresignSocialMediaRequest {
  mime_type: string;
  size_bytes: number;
  width?: number | null;
  height?: number | null;
  duration_sec?: number | null;
}

export interface PresignedSocialUploadResponse {
  asset: SocialMediaAssetDto;
  upload_url: string;
  upload_method: string;
  direct_s3: boolean;
}

export interface SocialPostTargetRequest {
  social_account_id: string;
  post_kind: SocialPostKindType;
  caption_override?: string | null;
  story_link_url?: string | null;
}

export interface CreateSocialPostRequest {
  title: string;
  body: string;
  save_as_draft?: boolean;
  scheduled_at?: string | null;
  publish_to_clients?: boolean;
  client_target_qr_id?: string | null;
  media_ids?: string[];
  targets?: SocialPostTargetRequest[];
  idempotency_key?: string | null;
}

export interface UpdateSocialPostRequest {
  title?: string;
  body?: string;
  scheduled_at?: string | null;
  approve_and_schedule?: boolean;
  media_ids?: string[];
}

export interface SocialPostTargetDto {
  id: string;
  social_account_id: string;
  account_display_name: string;
  platform: SocialPlatformType | string;
  post_kind: SocialPostKindType | string;
  caption_override?: string | null;
  story_link_url?: string | null;
  status: string;
  external_post_id?: string | null;
  external_url?: string | null;
  error_message?: string | null;
  published_at?: string | null;
}

export interface SocialPostDto {
  id: string;
  master_id: string;
  title: string;
  body: string;
  status: string;
  scheduled_at?: string | null;
  publish_to_clients: boolean;
  client_target_qr_id?: string | null;
  client_announcement_id?: string | null;
  media: SocialMediaAssetDto[];
  targets: SocialPostTargetDto[];
  created_by_agent: boolean;
  created_at: string;
  updated_at: string;
  published_at?: string | null;
}

export interface SocialPostListResponse {
  items: SocialPostDto[];
  next_cursor?: string | null;
}
