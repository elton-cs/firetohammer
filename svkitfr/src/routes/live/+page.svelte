<script lang="ts">
	import { onMount } from 'svelte';
	import { fade } from 'svelte/transition';
	import { resolve } from '$app/paths';
	import {
		apiUrl,
		createVerseStreamSource,
		getVerse,
		type StreamVersePayload
	} from '#lib/api/index.ts';
	import { gamificationState } from '#lib/state/gamification.svelte.ts';
	import { statsState } from '#lib/state/stats.svelte.ts';
	import { Button, StatBadge } from '#lib/ui/index.ts';

	let current = $state<StreamVersePayload | null>(null);
	let streamError = $state<string | null>(null);

	// Live audio playback state
	let audioEnabled = $state(true);
	let autoplayBlocked = $state(false);
	let audioEl = $state<HTMLAudioElement | null>(null);
	let audioCurrentSec = $state(0);
	let audioDurationSec = $state(0);
	let lastPlayedKey = '';
	let lastHeardVerseKey = '';
	let streamReceivedAt = 0;
	let playAbort: AbortController | null = null;
	let rafId: number | null = null;
	let activeWordIndex = $state<number | null>(null);
	let unrecordedProgressPct = $state(0);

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

	function stopProgressLoop() {
		if (rafId !== null) {
			cancelAnimationFrame(rafId);
			rafId = null;
		}
	}

	function startProgressLoop() {
		stopProgressLoop();
		const tick = () => {
			if (!audioEl || audioEl.paused || audioEl.ended) {
				rafId = null;
				return;
			}
			audioCurrentSec = audioEl.currentTime;
			rafId = requestAnimationFrame(tick);
		};
		rafId = requestAnimationFrame(tick);
	}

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
	const recordLabel = $derived(
		hasRecording ? 'FAN THIS FLAME (+25 XP)' : 'LIGHT THIS FIRE (+35 XP)'
	);
	const recordLabelCompact = $derived(hasRecording ? 'FAN FLAME' : 'LIGHT FIRE');
	const listenersCount = $derived(statsState.stats?.online_users ?? null);
	const readerSubtitle = $derived.by(() => {
		const reader = current?.recording?.reader;
		if (!reader) return null;
		const name = reader.name?.trim() || `Reader ${reader.id.slice(0, 6)}`;
		const country = reader.country?.trim();
		return country ? `${name} • ${country}` : name;
	});
	const readerInitial = $derived.by(() => {
		const reader = current?.recording?.reader;
		if (!reader) return '?';
		const name = reader.name?.trim();
		return name ? name[0].toUpperCase() : 'R';
	});
	const audioProgressPct = $derived.by(() => {
		if (!current?.recording) return 0;
		const total = audioDurationSec > 0 ? audioDurationSec : current.recording.duration_ms / 1000;
		if (total <= 0) return 0;
		return Math.min(100, Math.max(0, (audioCurrentSec / total) * 100));
	});
	const progressPct = $derived(current?.recording ? audioProgressPct : unrecordedProgressPct);
	const isLongVerse = $derived((current?.text.length ?? 0) > 220);

	$effect(() => {
		const verse = current;
		if (!verse) return;
		const key = `${verse.book}:${verse.chapter}:${verse.verse}`;
		if (lastHeardVerseKey !== key) {
			lastHeardVerseKey = key;
			gamificationState.recordVerseHeard();
		}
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

	$effect(() => {
		const verse = current;
		const wordCount = verseWordCount;
		if (!verse || verse.recording) {
			activeWordIndex = null;
			unrecordedProgressPct = 0;
			return;
		}

		let paceRaf: number | null = null;
		const updatePacing = () => {
			const driftMs = streamReceivedAt > 0 ? performance.now() - streamReceivedAt : 0;
			const durationMs = Math.max(1, verse.duration_ms);
			const elapsedMs = Math.max(0, Math.min(durationMs, verse.elapsed_ms + driftMs));
			unrecordedProgressPct = Math.min(100, Math.max(0, (elapsedMs / durationMs) * 100));
			if (verse.timing_mode === 'wpm' && wordCount > 0) {
				const clampedForWord = Math.min(durationMs - 1, elapsedMs);
				activeWordIndex = Math.min(
					wordCount - 1,
					Math.floor((clampedForWord / durationMs) * wordCount)
				);
			} else {
				activeWordIndex = null;
			}
			paceRaf = requestAnimationFrame(updatePacing);
		};
		updatePacing();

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
			stopProgressLoop();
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
		audioEl.src = apiUrl(rec.audio_url);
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
			stopProgressLoop();
			playAbort?.abort();
			audioEl.pause();
			if (!rec) {
				lastPlayedKey = '';
				audioCurrentSec = 0;
				audioDurationSec = 0;
			}
			return;
		}

		const key = `${verse.book}:${verse.chapter}:${verse.verse}:${rec.id}`;
		if (lastPlayedKey !== key) {
			lastPlayedKey = key;
			audioDurationSec = rec.duration_ms / 1000;
			audioCurrentSec = currentElapsedSec();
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

	function toggleAudio() {
		if (audioEnabled) {
			audioEnabled = false;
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
	preload="auto"
	onloadedmetadata={() => {
		if (audioEl && Number.isFinite(audioEl.duration) && audioEl.duration > 0) {
			audioDurationSec = audioEl.duration;
		}
	}}
	onplay={startProgressLoop}
	onplaying={startProgressLoop}
	onpause={stopProgressLoop}
	onseeked={() => {
		if (audioEl) {
			audioCurrentSec = audioEl.currentTime;
		}
	}}
	onended={() => {
		stopProgressLoop();
		if (audioDurationSec > 0) {
			audioCurrentSec = audioDurationSec;
		}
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
				class="ui-verse-pill"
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
				class="mx-auto max-w-3xl font-bold text-[var(--ink)] {isLongVerse
					? 'text-base leading-relaxed sm:text-xl'
					: 'ui-verse'}"
			>
				{#if current}
					{#if activeWordIndex !== null}
						{#each verseTokens as token, i (i)}
							{#if token.wordIndex === activeWordIndex}<span
									class="rounded-lg bg-[var(--gold-soft)] px-1.5 py-0.5 text-[var(--ink)] underline decoration-[var(--fire)] decoration-2 underline-offset-4"
								>
									{token.text}
								</span>{:else}{token.text}{/if}
						{/each}
					{:else}
						{current.text}
					{/if}
				{:else}
					Connecting to global stream…
				{/if}
			</p>

			{#if !current && streamError}
				<p class="mt-4 text-xs font-bold text-[var(--ink-muted)]">{streamError}</p>
			{/if}

			{#if autoplayBlocked && current?.recording}
				<div class="mt-6">
					<Button variant="primary" size="md" onclick={enableLiveAudio}>
						🔊 TAP TO HEAR LIVE AUDIO
					</Button>
				</div>
			{/if}
		</div>
	</div>

	<!-- Bottom Progress & Record CTA -->
	<footer
		class="-mx-4 flex shrink-0 flex-col items-center bg-[var(--bg)] px-4 pt-2 pb-[calc(1rem+env(safe-area-inset-bottom))] sm:-mx-6 sm:px-6 sm:pb-[calc(1.25rem+env(safe-area-inset-bottom))]"
	>
		<!-- Sound Toggle & Reader Info -->
		<div class="mb-3 flex w-full items-center gap-2 sm:gap-3">
			<Button
				circle
				variant={audioEnabled ? 'outline' : 'subtle'}
				size="md"
				onclick={toggleAudio}
				ariaLabel={audioEnabled ? 'Mute live audio' : 'Unmute live audio'}
				ariaPressed={audioEnabled}
				title={audioEnabled ? 'Sound on — click to mute' : 'Muted — click to unmute'}
			>
				{#if audioEnabled}
					<svg
						class="h-5 w-5"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2.25"
						stroke-linecap="round"
						stroke-linejoin="round"
						aria-hidden="true"
					>
						<path
							d="M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z"
						/>
						<path d="M16 9a5 5 0 0 1 0 6" />
						<path d="M19.364 18.364a9 9 0 0 0 0-12.728" />
					</svg>
				{:else}
					<svg
						class="h-5 w-5"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2.25"
						stroke-linecap="round"
						stroke-linejoin="round"
						aria-hidden="true"
					>
						<path
							d="M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z"
						/>
						<path d="m22 9-6 6" />
						<path d="m16 9 6 6" />
					</svg>
				{/if}
			</Button>

			{#if current && current.recording && readerSubtitle}
				<a
					href={resolve('/users/[id]', { id: current.recording.reader.id })}
					class="flex h-12 min-w-0 flex-1 items-center gap-2.5 rounded-2xl border-2 border-b-4 border-[var(--border)] bg-[var(--surface)] px-4 text-left text-xs font-bold text-[var(--ink-secondary)] transition-colors hover:border-[var(--sky)] hover:text-[var(--ink)] sm:text-sm"
				>
					<span class="flex h-4 shrink-0 items-end gap-0.5" aria-hidden="true">
						<span class="animate-eq-1 h-full w-1 rounded-full bg-[var(--brand)]"></span>
						<span class="animate-eq-2 h-full w-1 rounded-full bg-[var(--brand)]"></span>
						<span class="animate-eq-3 h-full w-1 rounded-full bg-[var(--brand)]"></span>
						<span class="animate-eq-4 h-full w-1 rounded-full bg-[var(--brand)]"></span>
					</span>
					<span
						class="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-[var(--sky)] text-[11px] font-extrabold text-white"
					>
						{readerInitial}
					</span>
					<span class="min-w-0 truncate">
						Read by <strong class="text-[var(--ink)]">{readerSubtitle}</strong>
					</span>
				</a>
			{/if}
		</div>

		{#if current}
			<div class="mb-4 w-full" transition:fade={{ duration: 200 }}>
				<div
					class="ui-progress-track !h-3.5"
					role="progressbar"
					aria-label={current.recording ? 'Audio playback progress' : 'Verse reading progress'}
					aria-valuemin={0}
					aria-valuemax={100}
					aria-valuenow={Math.round(progressPct)}
				>
					<div
						class="ui-progress-fill !bg-[var(--fire)] !transition-none"
						style:width="{progressPct}%"
					></div>
				</div>
			</div>
		{/if}

		<div class="grid min-h-12 w-full grid-cols-[auto_1fr_auto] items-center gap-2 sm:gap-3">
			<div class="shrink-0">
				<StatBadge icon="listeners" value={listenersCount} />
			</div>

			<!-- eslint-disable svelte/no-navigation-without-resolve -->
			<Button
				variant={hasRecording ? 'primary' : 'fire'}
				size="md"
				href={recordHref}
				ariaLabel={hasRecording ? 'Fan this flame' : 'Light this fire'}
				class="w-full min-w-0 !shrink px-3 text-xs whitespace-nowrap sm:px-5 sm:text-sm"
			>
				{hasRecording ? '✨' : '🔥'}
				<span class="sm:hidden">{recordLabelCompact}</span>
				<span class="hidden sm:inline">{recordLabel}</span>
			</Button>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->

			<div class="shrink-0">
				<StatBadge icon="our-fires" value={verseRecordingCount} flip />
			</div>
		</div>
	</footer>
</div>
