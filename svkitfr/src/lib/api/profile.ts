import { apiFetch, buildQuery } from './client';
import type {
	Paginated,
	ProfileRecordingItem,
	PublicUserProfile,
	RecordingStatus,
	UpdateProfileRequest,
	UserProfileResponse
} from './types';

export function updateProfile(body: UpdateProfileRequest): Promise<UserProfileResponse> {
	return apiFetch<UserProfileResponse>('/api/profile', {
		method: 'PATCH',
		body: JSON.stringify(body)
	});
}

export function getPublicUser(userId: string): Promise<PublicUserProfile> {
	return apiFetch<PublicUserProfile>(`/api/users/${encodeURIComponent(userId)}`);
}

export function getProfileRecordings(params?: {
	limit?: number;
	offset?: number;
	status?: RecordingStatus;
}): Promise<Paginated<ProfileRecordingItem>> {
	const qs = buildQuery({
		limit: params?.limit,
		offset: params?.offset,
		status: params?.status
	});
	return apiFetch<Paginated<ProfileRecordingItem>>(`/api/profile/recordings${qs}`);
}
