import { apiFetch, buildQuery } from './client';
import type {
	AcceptRecordingResponse,
	AdminRecordingItem,
	AdminRecordingSort,
	AdminReportItem,
	DismissReportsResponse,
	Paginated,
	RecordingStatus,
	RejectRecordingResponse,
	StreamRangeResponse,
	StreamTimingConfig,
	UpdateStreamRangeRequest
} from './types';

export function listAdminRecordings(params?: {
	limit?: number;
	offset?: number;
	status?: RecordingStatus;
	min_likes?: number;
	min_dislikes?: number;
	min_reports?: number;
	sort?: AdminRecordingSort;
}): Promise<Paginated<AdminRecordingItem>> {
	const qs = buildQuery({
		limit: params?.limit,
		offset: params?.offset,
		status: params?.status,
		min_likes: params?.min_likes,
		min_dislikes: params?.min_dislikes,
		min_reports: params?.min_reports,
		sort: params?.sort
	});
	return apiFetch<Paginated<AdminRecordingItem>>(`/api/admin/recordings${qs}`);
}

export function acceptRecording(recordingId: string): Promise<AcceptRecordingResponse> {
	return apiFetch<AcceptRecordingResponse>(
		`/api/admin/recordings/${encodeURIComponent(recordingId)}/accept`,
		{ method: 'POST' }
	);
}

export function rejectRecording(
	recordingId: string,
	reason?: string
): Promise<RejectRecordingResponse> {
	return apiFetch<RejectRecordingResponse>(
		`/api/admin/recordings/${encodeURIComponent(recordingId)}/reject`,
		{
			method: 'POST',
			body: JSON.stringify(reason ? { reason } : {})
		}
	);
}

export function listAdminReports(params?: {
	limit?: number;
	offset?: number;
}): Promise<Paginated<AdminReportItem>> {
	const qs = buildQuery({
		limit: params?.limit,
		offset: params?.offset
	});
	return apiFetch<Paginated<AdminReportItem>>(`/api/admin/reports${qs}`);
}

export function dismissRecordingReports(recordingId: string): Promise<DismissReportsResponse> {
	return apiFetch<DismissReportsResponse>(
		`/api/admin/recordings/${encodeURIComponent(recordingId)}/dismiss-reports`,
		{ method: 'POST' }
	);
}

export function getAdminStreamRange(): Promise<StreamRangeResponse> {
	return apiFetch<StreamRangeResponse>('/api/admin/stream-range');
}

export function updateAdminStreamRange(
	payload: UpdateStreamRangeRequest
): Promise<StreamRangeResponse> {
	return apiFetch<StreamRangeResponse>('/api/admin/stream-range', {
		method: 'PUT',
		body: JSON.stringify(payload)
	});
}

export function getAdminStreamTiming(): Promise<StreamTimingConfig> {
	return apiFetch<StreamTimingConfig>('/api/admin/stream-timing');
}

export function updateAdminStreamTiming(payload: StreamTimingConfig): Promise<StreamTimingConfig> {
	return apiFetch<StreamTimingConfig>('/api/admin/stream-timing', {
		method: 'PUT',
		body: JSON.stringify(payload)
	});
}
