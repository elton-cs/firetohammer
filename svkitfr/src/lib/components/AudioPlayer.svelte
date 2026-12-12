<script lang="ts">
	import { formatDurationMs } from '#lib/utils/format.ts';

	interface Props {
		src: string;
		durationMs?: number;
		compact?: boolean;
	}

	let { src, durationMs = 0, compact = false }: Props = $props();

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
		{src}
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

	<button
		type="button"
		onclick={togglePlay}
		class="btn {playing ? 'btn-primary' : ''} min-w-[68px] px-2.5 py-1 text-xs"
		aria-label={playing ? 'Pause audio' : 'Play audio'}
	>
		{playing ? 'Pause' : 'Play'}
	</button>

	<button
		type="button"
		onclick={handleSeek}
		aria-label="Seek audio"
		class="group relative flex h-5 flex-1 cursor-pointer items-center"
	>
		<span class="block h-[2px] w-full bg-[var(--border)]">
			<span
				class="block h-full bg-[var(--ink)] transition-[width] duration-75"
				style:width="{progressPct}%"
			></span>
		</span>
	</button>

	<span class="font-mono-meta text-xs text-[var(--ink-secondary)]">
		{formatDurationMs(currentMs)} / {formatDurationMs(totalMs)}
	</span>
</div>

{#if errorMsg}
	<p class="mt-1 text-xs text-[var(--ink-muted)]">{errorMsg}</p>
{/if}
