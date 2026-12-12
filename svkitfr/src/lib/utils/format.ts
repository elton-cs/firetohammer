import type { PublicUserProfile } from '#lib/api/index.ts';

export function formatDurationMs(ms: number): string {
	const totalSeconds = Math.max(0, Math.floor(ms / 1000));
	const minutes = Math.floor(totalSeconds / 60);
	const seconds = totalSeconds % 60;
	return `${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`;
}

export function formatReaderLabel(reader: PublicUserProfile): string {
	const parts: string[] = [];
	parts.push(reader.name?.trim() || `Reader ${reader.id.slice(0, 6)}`);
	if (reader.country) parts.push(reader.country);
	if (reader.age !== null && reader.age !== undefined) parts.push(`${reader.age}`);
	if (reader.gender) parts.push(reader.gender);
	return parts.join(' · ');
}

export function formatDateShort(iso: string): string {
	const d = new Date(iso);
	if (Number.isNaN(d.getTime())) return iso;
	return d.toLocaleDateString(undefined, {
		year: 'numeric',
		month: 'short',
		day: 'numeric'
	});
}
