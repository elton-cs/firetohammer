<script lang="ts">
	import { Pause, Play } from '@lucide/svelte';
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
	let measuredDurationMs = $state<number | null>(null);
	let errorMsg = $state<string | null>(null);

	const totalMs = $derived(measuredDurationMs ?? durationMs);

	function syncDurationFromAudio() {
		if (audioEl && Number.isFinite(audioEl.duration) && audioEl.duration > 0) {
			measuredDurationMs = Math.round(audioEl.duration * 1000);
		}
	}

	$effect(() => {
		// Reset playback state when src changes
		void src;
		playing = false;
		currentMs = 0;
		measuredDurationMs = null;
		errorMsg = null;
	});

	// 60fps progress loop while playing so the bar smoothly tracks exact audio position
	// regardless of clip duration, instead of waiting on ~250ms timeupdate ticks.
	$effect(() => {
		if (!playing || !audioEl) return;

		let rafId: number | null = null;
		const tick = () => {
			if (!audioEl) return;
			syncDurationFromAudio();
			const effectiveTotal = totalMs;
			const posMs = Math.max(0, audioEl.currentTime * 1000);
			currentMs = effectiveTotal > 0 ? Math.min(effectiveTotal, posMs) : posMs;
			if (!audioEl.paused && !audioEl.ended) {
				rafId = requestAnimationFrame(tick);
			}
		};
		tick();

		return () => {
			if (rafId !== null) cancelAnimationFrame(rafId);
		};
	});

	function togglePlay() {
		if (!audioEl) return;
		errorMsg = null;
		if (playing) {
			audioEl.pause();
		} else {
			if (audioEl.ended || (totalMs > 0 && currentMs >= totalMs)) {
				audioEl.currentTime = 0;
				currentMs = 0;
			}
			void audioEl.play().catch(() => {
				errorMsg = 'Playback unavailable';
				playing = false;
			});
		}
	}

	function handleSeek(e: MouseEvent) {
		if (!audioEl) return;
		syncDurationFromAudio();
		const effectiveTotal = totalMs;
		if (!effectiveTotal) return;
		const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
		const ratio = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
		audioEl.currentTime = (ratio * effectiveTotal) / 1000;
		currentMs = ratio * effectiveTotal;
	}

	const progressPct = $derived.by(() => {
		if (totalMs <= 0) return 0;
		return Math.min(100, Math.max(0, (currentMs / totalMs) * 100));
	});
</script>

<div class="flex items-center gap-3 {compact ? 'py-0.5' : 'py-2'}">
	<audio
		bind:this={audioEl}
		src={resolvedSrc}
		preload="metadata"
		onplay={() => (playing = true)}
		onpause={() => {
			playing = false;
			if (audioEl && !audioEl.ended) {
				currentMs = Math.max(0, audioEl.currentTime * 1000);
			}
		}}
		onended={() => {
			playing = false;
			syncDurationFromAudio();
			currentMs = totalMs > 0 ? totalMs : currentMs;
		}}
		ontimeupdate={() => {
			if (audioEl && !playing && !audioEl.ended) {
				currentMs = Math.max(0, audioEl.currentTime * 1000);
			}
		}}
		onloadedmetadata={syncDurationFromAudio}
		ondurationchange={syncDurationFromAudio}
		onerror={() => {
			playing = false;
			errorMsg = 'Audio unavailable';
		}}
	></audio>

	<Button
		square
		variant="outline"
		size={compact ? 'sm' : 'md'}
		active={playing}
		onclick={togglePlay}
		ariaLabel={playing ? 'Pause audio' : 'Play audio'}
		title={playing ? 'Pause' : 'Play'}
		class="shadow-xs"
	>
		{#if playing}
			<Pause class="h-4 w-4" fill="currentColor" strokeWidth={2} aria-hidden="true" />
		{:else}
			<Play class="h-4 w-4" fill="currentColor" strokeWidth={2} aria-hidden="true" />
		{/if}
	</Button>

	<div class="flex min-w-0 flex-1 flex-col gap-1">
		<button
			type="button"
			onclick={handleSeek}
			aria-label="Seek audio"
			class="group relative flex h-5 w-full cursor-pointer items-center"
		>
			<progress
				class="progress-instant progress h-2.5 w-full progress-primary transition-transform duration-150 group-hover:scale-y-125"
				value={progressPct}
				max="100"
			></progress>
		</button>

		<div
			class="flex items-center justify-between text-[11px] leading-none font-bold text-base-content/60 tabular-nums"
		>
			<span>{formatDurationMs(currentMs)}</span>
			<span>{formatDurationMs(totalMs)}</span>
		</div>
	</div>
</div>

{#if errorMsg}
	<p class="mt-1 text-xs font-bold text-error">{errorMsg}</p>
{/if}
