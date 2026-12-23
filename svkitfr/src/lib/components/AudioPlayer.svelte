<script lang="ts">
	import { apiUrl } from '#lib/api/index.ts';
	import { Button } from '#lib/ui/index.ts';
	import { formatDurationMs } from '#lib/utils/format.ts';

	interface Props {
		src: string;
		durationMs?: number;
		compact?: boolean;
	}

	let { src, durationMs = 0, compact = false }: Props = $props();
	const resolvedSrc = $derived(apiUrl(src));

	let audioEl = $state<HTMLAudioElement | null>(null);
	let playing = $state(false);
	let currentMs = $state(0);
	let totalMs = $derived(durationMs);
	let errorMsg = $state<string | null>(null);

	$effect(() => {
		// Reset playback state when src changes
		void src;
		playing = false;
		currentMs = 0;
		errorMsg = null;
	});

	function togglePlay() {
		if (!audioEl) return;
		errorMsg = null;
		if (playing) {
			audioEl.pause();
		} else {
			void audioEl.play().catch(() => {
				errorMsg = 'Playback unavailable';
				playing = false;
			});
		}
	}

	function handleSeek(e: MouseEvent) {
		if (!audioEl) return;
		const effectiveTotal = totalMs || (audioEl.duration ? audioEl.duration * 1000 : 0);
		if (!effectiveTotal) return;
		const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
		const ratio = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
		audioEl.currentTime = (ratio * effectiveTotal) / 1000;
		currentMs = ratio * effectiveTotal;
	}

	const progressPct = $derived.by(() => {
		const effectiveTotal = totalMs || 0;
		if (effectiveTotal <= 0) return 0;
		return Math.min(100, Math.max(0, (currentMs / effectiveTotal) * 100));
	});
</script>

<div class="flex items-center gap-3 {compact ? 'py-1' : 'py-2'}">
	<audio
		bind:this={audioEl}
		src={resolvedSrc}
		preload="metadata"
		onplay={() => (playing = true)}
		onpause={() => (playing = false)}
		onended={() => {
			playing = false;
			currentMs = 0;
		}}
		ontimeupdate={() => {
			if (audioEl) currentMs = audioEl.currentTime * 1000;
		}}
		onloadedmetadata={() => {
			if (audioEl && Number.isFinite(audioEl.duration) && audioEl.duration > 0) {
				totalMs = Math.round(audioEl.duration * 1000);
			}
		}}
		onerror={() => {
			playing = false;
			errorMsg = 'Audio unavailable';
		}}
	></audio>

	<Button
		circle
		size={compact ? 'sm' : 'md'}
		active={playing}
		onclick={togglePlay}
		ariaLabel={playing ? 'Pause audio' : 'Play audio'}
		title={playing ? 'Pause' : 'Play'}
	>
		{#if playing}
			<svg class="h-4 w-4" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
				<rect x="6" y="4" width="4" height="16" rx="1" />
				<rect x="14" y="4" width="4" height="16" rx="1" />
			</svg>
		{:else}
			<svg
				class="h-4 w-4 translate-x-0.5"
				viewBox="0 0 24 24"
				fill="currentColor"
				aria-hidden="true"
			>
				<path d="M8 5v14l11-7z" />
			</svg>
		{/if}
	</Button>

	<button
		type="button"
		onclick={handleSeek}
		aria-label="Seek audio"
		class="ui-seek-btn group relative flex h-8 flex-1 cursor-pointer items-center"
	>
		<span class="ui-progress-track">
			<span class="ui-progress-fill block" style:width="{progressPct}%"></span>
		</span>
	</button>

	<span class="shrink-0 text-xs font-bold whitespace-nowrap text-[var(--ink-muted)] tabular-nums">
		{formatDurationMs(currentMs)} / {formatDurationMs(totalMs)}
	</span>
</div>

{#if errorMsg}
	<p class="mt-1 text-xs font-bold text-[var(--accent-rec)]">{errorMsg}</p>
{/if}
