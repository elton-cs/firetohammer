export type Role = 'user' | 'admin';
export type Gender = 'male' | 'female';
export type RecordingStatus = 'pending' | 'accepted' | 'rejected';
export type VoteKind = 'like' | 'dislike';
export type FeedSort = 'newest' | 'popular' | 'random';
export type AdminRecordingSort =
	'newest' | 'oldest' | 'likes_desc' | 'dislikes_desc' | 'reports_desc';

export interface AuthRequest {
	username: string;
	password: string;
}

export interface RegisterRequest {
	username: string;
	password: string;
	name: string;
	gender: Gender;
	country: string;
}

export interface AuthResponse {
	id: string;
	username: string;
	role: Role;
}

export interface UserProfileResponse {
	id: string;
	username: string;
	role: Role;
	name: string | null;
	gender: Gender | null;
	country: string | null;
}

export interface PublicUserProfile {
	id: string;
	name: string | null;
	gender: Gender | null;
	country: string | null;
}

export interface UpdateProfileRequest {
	name?: string | null;
	gender?: Gender | null;
	country?: string | null;
}

export interface Paginated<T> {
	items: T[];
	total: number;
}

export interface ProfileRecordingItem {
	id: string;
	book: string;
	chapter: number;
	verse: number;
	text: string;
	audio_url: string;
	duration_ms: number;
	status: RecordingStatus;
	rejection_reason: string | null;
	likes: number;
	dislikes: number;
	created_at: string;
}

export interface BookEntry {
	book: string;
	chapters: number[];
}

export interface VerseResponse {
	book: string;
	chapter: number;
	verse: number;
	text: string;
	recording_count: number;
	listen_count: number;
}

export interface ChapterVerseItem {
	verse: number;
	text: string;
	recording_count: number;
}

export interface ChapterResponse {
	book: string;
	chapter: number;
	verses: ChapterVerseItem[];
}

export interface UnrecordedVerseResponse {
	book: string;
	chapter: number;
	verse: number;
	text: string;
}

export interface StreamRecordingPayload {
	id: string;
	audio_url: string;
	duration_ms: number;
	likes: number;
	dislikes: number;
	reader: PublicUserProfile;
}

export interface StreamVersePayload {
	book: string;
	chapter: number;
	verse: number;
	text: string;
	elapsed_ms: number;
	duration_ms: number;
	timing_mode?: StreamTimingMode;
	recording_count?: number;
	online_users?: number;
	recording: StreamRecordingPayload | null;
}

export interface CreateRecordingResponse {
	id: string;
	user_id: string;
	book: string;
	chapter: number;
	verse: number;
	duration_ms: number;
	status: RecordingStatus;
	created_at: string;
}

export interface RandomRecordingResponse {
	id: string;
	book: string;
	chapter: number;
	verse: number;
	audio_url: string;
	duration_ms: number;
	likes: number;
	dislikes: number;
	user_vote: VoteKind | null;
	reader: PublicUserProfile;
}

export interface FeedRecordingItem {
	id: string;
	book: string;
	chapter: number;
	verse: number;
	text: string;
	audio_url: string;
	duration_ms: number;
	likes: number;
	dislikes: number;
	reports: number;
	user_vote: VoteKind | null;
	reader: PublicUserProfile;
	created_at: string;
}

export interface VoteResponse {
	id: string;
	likes: number;
	dislikes: number;
	user_vote: VoteKind | null;
}

export interface ReportResponse {
	id: string;
	reported: boolean;
}

export interface AdminRecordingItem {
	id: string;
	user_id: string;
	book: string;
	chapter: number;
	verse: number;
	text: string;
	audio_url: string;
	duration_ms: number;
	status: RecordingStatus;
	likes: number;
	dislikes: number;
	reports: number;
	created_at: string;
}

export interface AcceptRecordingResponse {
	id: string;
	status: RecordingStatus;
}

export interface RejectRecordingResponse {
	id: string;
	status: RecordingStatus;
	rejection_reason: string | null;
}

export interface AdminReportDetail {
	user_id: string;
	reason: string | null;
	created_at: string;
}

export interface AdminReportItem {
	recording_id: string;
	book: string;
	chapter: number;
	verse: number;
	text: string;
	audio_url: string;
	reports: AdminReportDetail[];
}

export interface DismissReportsResponse {
	id: string;
	reports_dismissed: boolean;
}

export interface GlobalStatsResponse {
	total_recordings: number;
	total_listens: number;
	recorded_verses: number;
	total_verses: number;
	online_users: number;
}

export interface ProfileStatsResponse {
	total_recordings: number;
	unique_recordings: number;
	total_listens: number;
	unique_listens: number;
	total_verses: number;
}

export interface ProfileVerseStatsResponse {
	book: string;
	chapter: number;
	verse: number;
	recording_count: number;
	listen_count: number;
}

export interface ChapterRef {
	book: string;
	chapter: number;
}

export type StreamRangeMode = 'full' | 'range';

export interface StreamRangeResponse {
	mode: StreamRangeMode;
	start: ChapterRef | null;
	end: ChapterRef | null;
	chapter_count: number;
	verse_count: number;
}

export interface UpdateStreamRangeRequest {
	mode: StreamRangeMode;
	start?: ChapterRef | null;
	end?: ChapterRef | null;
}

export type StreamTimingMode = 'wpm' | 'fixed_seconds';

export interface StreamTimingConfig {
	mode: StreamTimingMode;
	fixed_seconds: number;
	wpm: number;
}
