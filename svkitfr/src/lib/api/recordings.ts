import { apiFetch, apiUrl, buildQuery } from './client';
import type {
	CreateRecordingResponse,
	FeedRecordingItem,
	FeedSort,
	Paginated,
	RandomRecordingResponse,
	ReportResponse,
	VoteResponse
} from './types';

export function uploadRecording(
	book: string,
	chapter: number,
	verse: number,
	audioBlob: Blob
): Promise<CreateRecordingResponse> {
	const form = new FormData();
	form.append('audio', audioBlob, 'recording.webm');
	return apiFetch<CreateRecordingResponse>(
		`/api/verses/${encodeURIComponent(book)}/${chapter}/${verse}/recordings`,
		{
			method: 'POST',
			body: form
		}
	);
}

export function getRandomVerseRecording(
	book: string,
	chapter: number,
	verse: number
): Promise<RandomRecordingResponse> {
	return apiFetch<RandomRecordingResponse>(
		`/api/verses/${encodeURIComponent(book)}/${chapter}/${verse}/recordings/random`
	);
}

export function getRecordingsFeed(params?: {
	limit?: number;
	offset?: number;
	sort?: FeedSort;
}): Promise<Paginated<FeedRecordingItem>> {
	const qs = buildQuery({
		limit: params?.limit,
		offset: params?.offset,
		sort: params?.sort
	});
	return apiFetch<Paginated<FeedRecordingItem>>(`/api/recordings/feed${qs}`);
}

export function getRecordingAudioUrl(recordingId: string): string {
	return apiUrl(`/api/recordings/${encodeURIComponent(recordingId)}/audio`);
}

export function deleteRecording(recordingId: string): Promise<void> {
	return apiFetch<void>(`/api/recordings/${encodeURIComponent(recordingId)}`, {
		method: 'DELETE'
	});
}

export function likeRecording(recordingId: string): Promise<VoteResponse> {
	return apiFetch<VoteResponse>(`/api/recordings/${encodeURIComponent(recordingId)}/like`, {
		method: 'POST'
	});
}

export function dislikeRecording(recordingId: string): Promise<VoteResponse> {
	return apiFetch<VoteResponse>(`/api/recordings/${encodeURIComponent(recordingId)}/dislike`, {
		method: 'POST'
	});
}

export function clearRecordingVote(recordingId: string): Promise<VoteResponse> {
	return apiFetch<VoteResponse>(`/api/recordings/${encodeURIComponent(recordingId)}/vote`, {
		method: 'DELETE'
	});
}

export function reportRecording(recordingId: string, reason?: string): Promise<ReportResponse> {
	return apiFetch<ReportResponse>(`/api/recordings/${encodeURIComponent(recordingId)}/report`, {
		method: 'POST',
		body: JSON.stringify(reason ? { reason } : {})
	});
}
