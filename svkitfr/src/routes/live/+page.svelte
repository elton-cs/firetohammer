<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { createVerseStreamSource, getVerse, type StreamVersePayload } from '#lib/api/index.ts';
	import { statsState } from '#lib/state/stats.svelte.ts';
	import { Button, StatBadge } from '#lib/ui/index.ts';

	let current = $state<StreamVersePayload | null>(null);
	let streamError = $state<string | null>(null);

	// Live audio playback state
	let audioEnabled = $state(true);
	let autoplayBlocked = $state(false);
	let audioEl = $state<HTMLAudioElement | null>(null);
	let lastPlayedKey = '';
	let streamReceivedAt = 0;
	let playAbort: AbortController | null = null;

	const recordHref = $derived(
		current
			? `${resolve('/record')}?book=${encodeURIComponent(current.book)}&chapter=${current.chapter}&verse=${current.verse}`
			: resolve('/record')
	);

	let verseRecordingCount = $state<number | null>(null);
	let lastFetchedVerseKey = '';

	const hasRecording = $derived(
		Boolean(current?.recording) || (verseRecordingCount !== null && verseRecordingCount > 0)
	);
	const recordLabel = $derived(hasRecording ? 'FAN THIS FLAME' : 'LIGHT THIS FIRE');
	const listenersCount = $derived(statsState.stats?.online_users ?? null);

	$effect(() => {
		const verse = current;
		if (!verse) return;
		const key = `${verse.book}:${verse.chapter}:${verse.verse}`;
		if (lastFetchedVerseKey === key) return;
		lastFetchedVerseKey = key;
		void getVerse(verse.book, verse.chapter, verse.verse)
			.then((res) => {
				if (lastFetchedVerseKey === key) {
					verseRecordingCount = res.recording_count;
				}
			})
			.catch(() => {
				// Keep previous or fallback value if lookup fails.
			});
	});

	onMount(() => {
		const source = createVerseStreamSource();

		source.onopen = () => {
			streamError = null;
		};

		source.onmessage = (event: MessageEvent<string>) => {
			try {
				const payload = JSON.parse(event.data) as StreamVersePayload;
				current = payload;
				streamReceivedAt = performance.now();
				streamError = null;
			} catch {
				// Ignore malformed SSE frames
			}
		};

		source.onerror = () => {
			streamError = 'Reconnecting to live stream...';
		};

		return () => {
			playAbort?.abort();
			source.close();
		};
	});

	function currentElapsedSec(): number {
		if (!current) return 0;
		const driftMs = streamReceivedAt > 0 ? performance.now() - streamReceivedAt : 0;
		return Math.max(0, Math.min(current.duration_ms, current.elapsed_ms + driftMs)) / 1000;
	}

	function startAudioForCurrent(rec: NonNullable<StreamVersePayload['recording']>) {
		if (!audioEl) return;
		playAbort?.abort();
		playAbort = new AbortController();
		const { signal } = playAbort;

		const playNow = () => {
			if (!audioEl || !audioEnabled || signal.aborted) return;
			void audioEl.play().then(
				() => {
					if (!signal.aborted) autoplayBlocked = false;
				},
				() => {
					if (!signal.aborted) {
						autoplayBlocked = true;
						audioEnabled = false;
					}
				}
			);
		};

		const seekAndPlay = () => {
			if (!audioEl || !audioEnabled || signal.aborted) return;
			const targetSec = currentElapsedSec();
			const knownDurationSec =
				Number.isFinite(audioEl.duration) && audioEl.duration > 0
					? audioEl.duration
					: rec.duration_ms / 1000;

			if (targetSec > 0.15) {
				if (knownDurationSec > 0 && targetSec >= knownDurationSec - 0.1) {
					return;
				}
				audioEl.currentTime = targetSec;
				if (audioEl.seeking) {
					audioEl.addEventListener('seeked', playNow, { once: true, signal });
					return;
				}
			}
			playNow();
		};

		audioEl.pause();
		audioEl.src = rec.audio_url;
		audioEl.load();

		if (audioEl.readyState >= 1) {
			seekAndPlay();
		} else {
			audioEl.addEventListener('loadedmetadata', seekAndPlay, { once: true, signal });
		}
	}

	$effect(() => {
		const verse = current;
		const rec = verse?.recording ?? null;
		if (!audioEl) return;

		if (!audioEnabled || !rec || !verse) {
			playAbort?.abort();
			audioEl.pause();
			if (!rec) lastPlayedKey = '';
			return;
		}

		const key = `${verse.book}:${verse.chapter}:${verse.verse}:${rec.id}`;
		if (lastPlayedKey !== key) {
			lastPlayedKey = key;
			startAudioForCurrent(rec);
		}
	});

	function enableLiveAudio() {
		audioEnabled = true;
		autoplayBlocked = false;
		if (current?.recording && audioEl) {
			lastPlayedKey = `${current.book}:${current.chapter}:${current.verse}:${current.recording.id}`;
			startAudioForCurrent(current.recording);
		}
	}
</script>

<svelte:head>
	<title>
		{current ? `${current.book.toUpperCase()} ${current.chapter}:${current.verse}` : 'Hammer to Fire'}
	</title>
</svelte:head>

<audio bind:this={audioEl} preload="auto"></audio>

<div class="flex flex-1 flex-col">
	<div class="flex flex-1 items-center justify-center">
		<div class="max-w-3xl text-center">
			<p class="text-2xl leading-relaxed font-medium md:text-3xl">
				{current ? current.text : 'Loading…'}
			</p>
			{#if current}
				<p class="mt-6 text-sm text-[var(--ink-muted)] uppercase">
					<a
						href={resolve('/bible/[book]/[chapter]', {
							book: current.book,
							chapter: String(current.chapter)
						})}
						class="hover:text-[var(--ink)] hover:underline"
					>
						{current.book} {current.chapter}:{current.verse}
					</a>
				</p>
			{:else if streamError}
				<p class="mt-4 text-xs text-[var(--ink-muted)]">{streamError}</p>
			{/if}

			{#if autoplayBlocked && current?.recording}
				<div class="mt-6">
					<Button variant="primary" size="sm" onclick={enableLiveAudio}>
						LISTEN LIVE
					</Button>
				</div>
			{/if}
		</div>
	</div>

	<footer class="relative flex flex-col items-center pt-6 pb-7">
		<div class="flex min-h-12 w-full items-center justify-between gap-3">
			<StatBadge icon="listeners" value={listenersCount} />
			<!-- eslint-disable svelte/no-navigation-without-resolve -->
			<a
				href={recordHref}
				class="inline-flex min-w-20 items-center justify-center rounded-full border border-[var(--border-strong)] bg-[var(--bg)] px-4 py-2 text-sm font-bold text-[var(--ink-muted)] transition-colors hover:border-[var(--border-ink)] hover:bg-[var(--inv-bg)] hover:text-[var(--inv-ink)] sm:min-w-28"
				aria-label={hasRecording ? 'Fan this flame' : 'Light this fire'}
			>
				{recordLabel}
			</a>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
			<StatBadge icon="recordings" value={verseRecordingCount} flip />
		</div>
	</footer>
</div>
