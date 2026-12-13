import { apiFetch, apiUrl } from './client';
import type { BookEntry, ChapterResponse, UnrecordedVerseResponse, VerseResponse } from './types';

export function getBooks(): Promise<BookEntry[]> {
	return apiFetch<BookEntry[]>('/api/verses/books');
}

export function getChapter(book: string, chapter: number): Promise<ChapterResponse> {
	return apiFetch<ChapterResponse>(`/api/verses/${encodeURIComponent(book)}/${chapter}`);
}

export function getVerse(book: string, chapter: number, verse: number): Promise<VerseResponse> {
	return apiFetch<VerseResponse>(`/api/verses/${encodeURIComponent(book)}/${chapter}/${verse}`);
}

export function getRandomUnrecordedVerse(): Promise<UnrecordedVerseResponse> {
	return apiFetch<UnrecordedVerseResponse>('/api/verses/unrecorded/random');
}

export function createVerseStreamSource(): EventSource {
	return new EventSource(apiUrl('/api/verses/stream'), { withCredentials: true });
}
