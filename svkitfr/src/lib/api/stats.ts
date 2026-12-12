import { apiFetch } from './client';
import type { GlobalStatsResponse, ProfileStatsResponse, ProfileVerseStatsResponse } from './types';

export function getGlobalStats(): Promise<GlobalStatsResponse> {
	return apiFetch<GlobalStatsResponse>('/api/stats');
}

export function getProfileStats(): Promise<ProfileStatsResponse> {
	return apiFetch<ProfileStatsResponse>('/api/profile/stats');
}

export function getProfileVerseStats(
	book: string,
	chapter: number,
	verse: number
): Promise<ProfileVerseStatsResponse> {
	return apiFetch<ProfileVerseStatsResponse>(
		`/api/profile/verses/${encodeURIComponent(book)}/${chapter}/${verse}/stats`
	);
}
