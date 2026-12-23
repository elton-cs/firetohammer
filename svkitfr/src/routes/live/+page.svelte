<script lang="ts">
	import { onMount } from 'svelte';
	import { fade } from 'svelte/transition';
	import { Volume2, VolumeX } from '@lucide/svelte';
	import { resolve } from '$app/paths';
	import { apiUrl, createVerseStreamSource, type StreamVersePayload } from '#lib/api/index.ts';
	import { gamificationState } from '#lib/state/gamification.svelte.ts';
	import { Button, StatBadge } from '#lib/ui/index.ts';

	let current = $state<StreamVersePayload | null>(null);
	let streamError = $state<string | null>(null);
	let liveOnlineUsers = $state<number | null>(null);

	const MUTE_STORAGE_KEY = 'fth_live_muted';

	function getInitialAudioEnabled(): boolean {
		if (typeof localStorage === 'undefined') return true;
		try {
			return localStorage.getItem(MUTE_STORAGE_KEY) !== 'true';
		} catch {
			return true;
		}
	}

	function persistMuted(muted: boolean) {
		if (typeof localStorage === 'undefined') return;
		try {
			localStorage.setItem(MUTE_STORAGE_KEY, muted ? 'true' : 'false');
		} catch {
			// Ignore storage errors
		}
	}

	// Live audio playback state
	let audioEnabled = $state(getInitialAudioEnabled());
	let autoplayBlocked = $state(false);
	let audioLoadError = $state(false);
	let audioEl = $state<HTMLAudioElement | null>(null);
	let audioPlaying = $state(false);
	let lastPlayedKey = '';
	let lastHeardVerseKey = '';
	let streamReceivedAt = 0;
	let playAbort: AbortController | null = null;
	let activeWordIndex = $state<number | null>(null);
	let progressPct = $state(0);

	const verseTokens = $derived.by(() => {
		if (!current) return [];
		let wordIdx = 0;
		return current.text
			.split(/(\s+)/)
			.filter((part) => part.length > 0)
			.map((part) => ({
				text: part,
				wordIndex: /^\s+$/.test(part) ? null : wordIdx++
			}));
	});
	const verseWordCount = $derived(
		verseTokens.reduce((count, token) => count + (token.wordIndex !== null ? 1 : 0), 0)
	);

	const recordHref = $derived(
		current
			? `${resolve('/record')}?book=${encodeURIComponent(current.book)}&chapter=${current.chapter}&verse=${current.verse}`
			: resolve('/record')
	);

	const verseRecordingCount = $derived(current?.recording_count ?? null);

	const hasRecording = $derived(
		Boolean(current?.recording) || (verseRecordingCount !== null && verseRecordingCount > 0)
	);
	const recordLabel = $derived(hasRecording ? 'FAN THIS FLAME' : 'LIGHT THIS FIRE');
	const listenersCount = $derived(liveOnlineUsers ?? current?.online_users ?? null);
	const readerSubtitle = $derived.by(() => {
		const reader = current?.recording?.reader;
		if (!reader) return null;
		const name = reader.name?.trim() || `Reader ${reader.id.slice(0, 6)}`;
		const country = reader.country?.trim();
		return country ? `${name}, ${country}` : name;
	});
	const readerInitial = $derived.by(() => {
		const reader = current?.recording?.reader;
		if (!reader) return '?';
		const name = reader.name?.trim();
		return name ? name[0].toUpperCase() : 'R';
	});
	const hasLiveReader = $derived(Boolean(current?.recording && readerSubtitle));
	const isWaveformActive = $derived(
		hasLiveReader && audioEnabled && !autoplayBlocked && !audioLoadError && audioPlaying
	);
	const isLongVerse = $derived((current?.text.length ?? 0) > 220);

	$effect(() => {
		const verse = current;
		if (!verse) return;
		const key = `${verse.book}:${verse.chapter}:${verse.verse}`;
		if (lastHeardVerseKey !== key) {
			lastHeardVerseKey = key;
			gamificationState.recordVerseHeard();
		}
	});

	// Single unified progress loop: stays synced with active audio when playing,
	// and seamlessly tracks the live stream clock when muted, loading, errored, or unrecorded.
	$effect(() => {
		const verse = current;
		const wordCount = verseWordCount;
		if (!verse) {
			activeWordIndex = null;
			progressPct = 0;
			return;
		}

		const durationMs = Math.max(1, verse.duration_ms);
		let maxPctForVerse = Math.min(100, Math.max(0, (verse.elapsed_ms / durationMs) * 100));
		let paceRaf: number | null = null;

		const updateProgress = () => {
			const rec = verse.recording;
			const driftMs = streamReceivedAt > 0 ? Math.max(0, performance.now() - streamReceivedAt) : 0;
			const streamElapsedMs = Math.max(0, Math.min(durationMs, verse.elapsed_ms + driftMs));

			if (rec && audioEl && !audioLoadError && audioEl.ended) {
				maxPctForVerse = 100;
				progressPct = 100;
				activeWordIndex = null;
			} else if (rec && audioEl && !audioEl.paused && !audioEl.ended && !audioLoadError) {
				const audioElapsedMs = Math.max(0, audioEl.currentTime * 1000);
				const audioTotalMs =
					Number.isFinite(audioEl.duration) && audioEl.duration > 0
						? Math.min(durationMs, audioEl.duration * 1000)
						: durationMs;
				const pct = Math.min(100, Math.max(0, (audioElapsedMs / Math.max(1, audioTotalMs)) * 100));
				maxPctForVerse = Math.max(maxPctForVerse, pct);
				progressPct = maxPctForVerse;
				activeWordIndex = null;
			} else {
				const pct = Math.min(100, Math.max(0, (streamElapsedMs / durationMs) * 100));
				maxPctForVerse = Math.max(maxPctForVerse, pct);
				progressPct = maxPctForVerse;

				if (!rec && verse.timing_mode === 'wpm' && wordCount > 0) {
					const clampedForWord = Math.min(durationMs - 1, streamElapsedMs);
					activeWordIndex = Math.min(
						wordCount - 1,
						Math.floor((clampedForWord / durationMs) * wordCount)
					);
				} else {
					activeWordIndex = null;
				}
			}

			paceRaf = requestAnimationFrame(updateProgress);
		};
		updateProgress();

		return () => {
			if (paceRaf !== null) {
				cancelAnimationFrame(paceRaf);
			}
		};
	});

	onMount(() => {
		const source = createVerseStreamSource();

		source.onopen = () => {
			streamError = null;
		};

		source.onmessage = (event: MessageEvent<string>) => {
			try {
				const payload = JSON.parse(event.data) as StreamVersePayload;
				streamReceivedAt = performance.now();
				current = payload;
				if (typeof payload.online_users === 'number') {
					liveOnlineUsers = payload.online_users;
				}
				streamError = null;
			} catch {
				// Ignore malformed SSE frames
			}
		};

		source.addEventListener('online', (event: MessageEvent<string>) => {
			try {
				const data = JSON.parse(event.data) as { online_users?: number };
				if (typeof data.online_users === 'number') {
					liveOnlineUsers = data.online_users;
				}
			} catch {
				// Ignore malformed online event frames
			}
		});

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
		const durationMs = Math.max(1, current.duration_ms);
		return Math.max(0, Math.min(durationMs, current.elapsed_ms + driftMs)) / 1000;
	}

	function startAudioForCurrent(rec: NonNullable<StreamVersePayload['recording']>) {
		if (!audioEl) return;
		playAbort?.abort();
		playAbort = new AbortController();
		const { signal } = playAbort;
		audioLoadError = false;

		const playNow = () => {
			if (!audioEl || signal.aborted) return;
			audioEl.muted = !audioEnabled;
			void audioEl.play().then(
				() => {
					if (!signal.aborted) {
						autoplayBlocked = false;
						audioPlaying = true;
					}
				},
				() => {
					if (!signal.aborted) {
						audioPlaying = false;
						if (audioEnabled) {
							autoplayBlocked = true;
							audioEnabled = false;
						}
					}
				}
			);
		};

		const seekAndPlay = () => {
			if (!audioEl || signal.aborted) return;
			const targetSec = currentElapsedSec();
			const knownDurationSec =
				Number.isFinite(audioEl.duration) && audioEl.duration > 0
					? audioEl.duration
					: rec.duration_ms / 1000;

			if (targetSec > 0.04) {
				if (knownDurationSec > 0 && targetSec >= knownDurationSec - 0.05) {
					audioPlaying = false;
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
		audioPlaying = false;
		audioEl.muted = !audioEnabled;
		audioEl.src = apiUrl(rec.audio_url);
		audioEl.load();

		if (audioEl.readyState >= 1) {
			seekAndPlay();
		} else {
			audioEl.addEventListener('loadedmetadata', seekAndPlay, { once: true, signal });
		}
	}

	// Keep muted state synchronized without pausing/reloading the audio element
	$effect(() => {
		if (audioEl) {
			audioEl.muted = !audioEnabled;
		}
	});

	// Load/start audio whenever the live recording changes (independent of mute state)
	$effect(() => {
		const verse = current;
		const rec = verse?.recording ?? null;
		if (!audioEl) return;

		if (!rec || !verse) {
			playAbort?.abort();
			audioEl.pause();
			audioPlaying = false;
			audioLoadError = false;
			autoplayBlocked = false;
			lastPlayedKey = '';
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
		persistMuted(false);
		if (!audioEl || !current?.recording) return;
		audioEl.muted = false;

		const key = `${current.book}:${current.chapter}:${current.verse}:${current.recording.id}`;
		if (lastPlayedKey === key && audioEl.src && !audioLoadError) {
			if (audioEl.paused || audioEl.ended) {
				const targetSec = currentElapsedSec();
				const knownDurationSec =
					Number.isFinite(audioEl.duration) && audioEl.duration > 0
						? audioEl.duration
						: current.recording.duration_ms / 1000;
				if (knownDurationSec > 0 && targetSec < knownDurationSec - 0.1) {
					audioEl.currentTime = targetSec;
					void audioEl.play().then(
						() => {
							audioPlaying = true;
						},
						() => {
							autoplayBlocked = true;
							audioEnabled = false;
						}
					);
				}
			}
		} else {
			lastPlayedKey = key;
			startAudioForCurrent(current.recording);
		}
	}

	function toggleAudio() {
		if (audioEnabled) {
			audioEnabled = false;
			autoplayBlocked = false;
			persistMuted(true);
			if (audioEl) {
				audioEl.muted = true;
			}
		} else {
			enableLiveAudio();
		}
	}
</script>

<svelte:head>
	<title>
		{current
			? `${current.book.toUpperCase()} ${current.chapter}:${current.verse} — Listen Live`
			: 'Fire to Hammer — Listen Live'}
	</title>
</svelte:head>

<audio
	bind:this={audioEl}
	muted={!audioEnabled}
	preload="auto"
	onplay={() => (audioPlaying = true)}
	onplaying={() => (audioPlaying = true)}
	onpause={() => (audioPlaying = false)}
	onended={() => (audioPlaying = false)}
	onerror={() => {
		audioPlaying = false;
		audioLoadError = true;
	}}
></audio>

<div class="flex min-h-0 flex-1 flex-col gap-3">
	<!-- Top Fixed Verse Reference -->
	<div class="flex min-h-8 shrink-0 justify-center">
		{#if current}
			<a
				href={resolve('/read/[book]/[chapter]', {
					book: current.book,
					chapter: String(current.chapter)
				})}
				class="btn border-base-300 bg-base-100 text-xs font-extrabold tracking-wider uppercase btn-sm hover:border-secondary hover:text-secondary"
			>
				{current.book}
				{current.chapter}:{current.verse}
			</a>
		{/if}
	</div>

	<!-- Center Stage -->
	<div class="flex min-h-0 flex-1 items-center justify-center py-2">
		<div class="max-h-full w-full overflow-y-auto px-1 py-2 text-center">
			<p
				class="mx-auto max-w-3xl font-bold text-base-content {isLongVerse
					? 'text-base leading-relaxed sm:text-xl'
					: 'ui-verse'}"
			>
				{#if current}
					{#if activeWordIndex !== null}
						{#each verseTokens as token, i (i)}
							{#if token.wordIndex === activeWordIndex}<span
									class="rounded-field bg-warning/25 px-1.5 py-0.5 text-base-content underline decoration-secondary decoration-2 underline-offset-4"
								>
									{token.text}
								</span>{:else}{token.text}{/if}
						{/each}
					{:else}
						{current.text}
					{/if}
				{:else}
					<span class="inline-flex items-center gap-3 text-base-content/60">
						<span class="loading loading-md loading-spinner"></span>
						<span>Connecting to global stream…</span>
					</span>
				{/if}
			</p>

			{#if !current && streamError}
				<p class="mt-4 text-xs font-bold text-base-content/60">{streamError}</p>
			{/if}

			{#if autoplayBlocked && current?.recording}
				<div class="mt-6">
					<Button variant="primary" size="md" onclick={enableLiveAudio}>
						TAP TO HEAR LIVE AUDIO
					</Button>
				</div>
			{/if}
		</div>
	</div>

	<!-- Bottom Progress & Record CTA -->
	<footer
		class="-mx-4 flex shrink-0 flex-col items-center px-4 pt-2 pb-[calc(1rem+env(safe-area-inset-bottom))] sm:-mx-6 sm:px-6 sm:pb-[calc(1.25rem+env(safe-area-inset-bottom))]"
	>
		<!-- Sound Toggle & Reader Info -->
		<div class="mb-3 flex w-full items-center gap-2 sm:gap-3">
			<Button
				square
				variant="outline"
				size="md"
				onclick={toggleAudio}
				ariaLabel={audioEnabled ? 'Mute live audio' : 'Unmute live audio'}
				ariaPressed={audioEnabled}
				title={audioEnabled ? 'Sound on — click to mute' : 'Muted — click to unmute'}
				class="h-12 w-12 shadow-xs {audioEnabled ? '' : 'text-base-content/50'}"
			>
				{#if audioEnabled}
					<Volume2 class="h-5 w-5" strokeWidth={2.25} aria-hidden="true" />
				{:else}
					<VolumeX class="h-5 w-5" strokeWidth={2.25} aria-hidden="true" />
				{/if}
			</Button>

			{#if current}
				<!-- eslint-disable svelte/no-navigation-without-resolve -->
				<a
					href={hasLiveReader && current.recording
						? resolve('/users/[id]', { id: current.recording.reader.id })
						: recordHref}
					class="btn h-12 min-w-0 flex-1 justify-start gap-2.5 border-base-300 bg-base-100 px-3.5 text-left text-xs font-extrabold shadow-xs btn-md hover:bg-base-200 sm:text-sm {hasLiveReader
						? 'text-base-content'
						: 'text-base-content/60 hover:text-base-content'}"
				>
					{#if hasLiveReader}
						<span class="avatar avatar-placeholder shrink-0" aria-hidden="true">
							<span
								class="flex h-7 w-7 items-center justify-center rounded-field bg-info text-xs font-extrabold text-info-content"
							>
								{readerInitial}
							</span>
						</span>
					{/if}
					<span class="min-w-0 truncate">
						{hasLiveReader ? readerSubtitle : 'No voices yet. Be the first.'}
					</span>
					<span class="ml-auto flex h-4 shrink-0 items-end gap-0.5" aria-hidden="true">
						<span
							class="w-1 rounded-xs bg-secondary {isWaveformActive ? 'animate-eq-1 h-full' : 'h-1'}"
						></span>
						<span
							class="w-1 rounded-xs bg-secondary {isWaveformActive ? 'animate-eq-2 h-full' : 'h-1'}"
						></span>
						<span
							class="w-1 rounded-xs bg-secondary {isWaveformActive ? 'animate-eq-3 h-full' : 'h-1'}"
						></span>
						<span
							class="w-1 rounded-xs bg-secondary {isWaveformActive ? 'animate-eq-4 h-full' : 'h-1'}"
						></span>
					</span>
				</a>
				<!-- eslint-enable svelte/no-navigation-without-resolve -->
			{/if}
		</div>

		{#if current}
			<div class="mb-4 w-full" transition:fade={{ duration: 200 }}>
				<progress
					class="progress-instant progress h-3 w-full progress-secondary"
					value={progressPct}
					max="100"
					aria-label={current.recording ? 'Audio playback progress' : 'Verse reading progress'}
				></progress>
			</div>
		{/if}

		<div
			class="grid min-h-12 w-full grid-cols-[auto_minmax(0,1fr)_minmax(9.5rem,2fr)_minmax(0,1fr)_auto] items-center gap-1 sm:gap-3"
		>
			<div class="shrink-0">
				<StatBadge icon="listeners" value={listenersCount} />
			</div>

			<div class="pointer-events-none invisible min-w-0" aria-hidden="true"></div>

			<!-- eslint-disable svelte/no-navigation-without-resolve -->
			<Button
				variant="fire"
				size="md"
				href={recordHref}
				ariaLabel={hasRecording ? 'Fan this flame' : 'Light this fire'}
				class="w-full min-w-0 shrink px-3 text-xs whitespace-nowrap sm:px-5 sm:text-sm"
			>
				{recordLabel}
			</Button>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->

			<div class="pointer-events-none invisible min-w-0" aria-hidden="true"></div>

			<div class="shrink-0">
				<StatBadge icon="our-fires" value={verseRecordingCount} flip />
			</div>
		</div>
	</footer>
</div>
