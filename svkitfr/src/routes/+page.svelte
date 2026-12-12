<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import {
		createVerseStreamSource,
		type StreamVersePayload,
		type VoteKind,
		type VoteResponse
	} from '#lib/api/index.ts';
	import ReportDialog from '#lib/components/ReportDialog.svelte';
	import VoteBar from '#lib/components/VoteBar.svelte';
	import { statsState } from '#lib/state/stats.svelte.ts';
	import { formatDurationMs, formatReaderLabel } from '#lib/utils/format.ts';

	let current = $state<StreamVersePayload | null>(null);
	let connected = $state(false);
	let streamError = $state<string | null>(null);
	let localElapsedMs = $state(0);

	// Live audio playback state
	let audioEnabled = $state(true);
	let autoplayBlocked = $state(false);
	let audioEl = $state<HTMLAudioElement | null>(null);
	let lastPlayedKey = '';

	// Local vote overrides for the currently displayed recording
	let voteOverride = $state<{
		id: string;
		likes: number;
		dislikes: number;
		userVote: VoteKind | null;
	} | null>(null);
	let reportingRecordingId = $state<string | null>(null);

	onMount(() => {
		const source = createVerseStreamSource();

		source.onopen = () => {
			connected = true;
			streamError = null;
		};

		source.onmessage = (event: MessageEvent<string>) => {
			try {
				const payload = JSON.parse(event.data) as StreamVersePayload;
				const prevRecId = current?.recording?.id ?? null;
				current = payload;
				localElapsedMs = payload.elapsed_ms;
				connected = true;
				streamError = null;

				if (payload.recording?.id !== prevRecId) {
					voteOverride = null;
				}
			} catch {
				// Ignore malformed SSE frames
			}
		};

		source.onerror = () => {
			connected = false;
			streamError = 'Reconnecting to live stream...';
		};

		const tick = setInterval(() => {
			if (current) {
				localElapsedMs = Math.min(current.duration_ms, localElapsedMs + 100);
			}
		}, 100);

		return () => {
			clearInterval(tick);
			source.close();
		};
	});

	function startAudioForCurrent(
		rec: NonNullable<StreamVersePayload['recording']>,
		elapsedMs: number
	) {
		if (!audioEl) return;
		audioEl.src = rec.audio_url;
		audioEl.load();
		const targetSec = Math.max(0, elapsedMs / 1000);
		const seekAndPlay = () => {
			if (!audioEl || !audioEnabled) return;
			if (targetSec > 0.25 && Number.isFinite(audioEl.duration) && targetSec < audioEl.duration) {
				audioEl.currentTime = targetSec;
			}
			void audioEl.play().then(
				() => {
					autoplayBlocked = false;
				},
				() => {
					autoplayBlocked = true;
					audioEnabled = false;
				}
			);
		};
		if (audioEl.readyState >= 1) {
			seekAndPlay();
		} else {
			audioEl.addEventListener('loadedmetadata', seekAndPlay, { once: true });
			void audioEl.play().then(
				() => {
					autoplayBlocked = false;
				},
				() => {
					autoplayBlocked = true;
					audioEnabled = false;
				}
			);
		}
	}

	$effect(() => {
		const verse = current;
		const rec = verse?.recording ?? null;
		if (!audioEl) return;

		if (!audioEnabled || !rec || !verse) {
			audioEl.pause();
			if (!rec) lastPlayedKey = '';
			return;
		}

		const key = `${verse.book}:${verse.chapter}:${verse.verse}:${rec.id}`;
		if (lastPlayedKey !== key) {
			lastPlayedKey = key;
			startAudioForCurrent(rec, verse.elapsed_ms);
		}
	});

	function toggleLiveAudio() {
		audioEnabled = !audioEnabled;
		autoplayBlocked = false;
		if (!audioEnabled) {
			audioEl?.pause();
			lastPlayedKey = '';
		} else if (current?.recording && audioEl) {
			lastPlayedKey = `${current.book}:${current.chapter}:${current.verse}:${current.recording.id}`;
			startAudioForCurrent(current.recording, current.elapsed_ms);
		}
	}

	function handleVoteChange(res: VoteResponse) {
		voteOverride = {
			id: res.id,
			likes: res.likes,
			dislikes: res.dislikes,
			userVote: res.user_vote
		};
	}

	const progressPct = $derived.by(() => {
		if (!current || current.duration_ms <= 0) return 0;
		return Math.min(100, Math.max(0, (localElapsedMs / current.duration_ms) * 100));
	});

	const coveragePct = $derived.by(() => {
		const s = statsState.stats;
		if (!s || s.total_verses === 0) return 0;
		return ((s.recorded_verses / s.total_verses) * 100).toFixed(1);
	});
</script>

<audio bind:this={audioEl} preload="auto"></audio>

<div class="mx-auto flex max-w-3xl flex-col gap-10">
	<div
		class="flex flex-wrap items-center justify-between gap-4 border-b border-[var(--border)] pb-4"
	>
		<div class="flex items-center gap-3">
			<span class="badge-bw {connected ? 'badge-bw-solid' : ''}">
				{connected ? 'Live Stream' : 'Connecting'}
			</span>
			{#if streamError}
				<span class="text-xs text-[var(--ink-muted)]">{streamError}</span>
			{/if}
		</div>

		<div class="flex items-center gap-3">
			{#if autoplayBlocked}
				<span class="text-xs text-[var(--ink-muted)]">Click Listen Live to enable audio</span>
			{/if}
			<button
				type="button"
				onclick={toggleLiveAudio}
				class="btn {audioEnabled ? 'btn-primary' : ''} px-3 py-1.5 text-xs"
			>
				{audioEnabled ? 'Audio: On' : 'Listen Live'}
			</button>
		</div>
	</div>

	{#if current}
		<section class="py-6 sm:py-10">
			<div class="mb-6 flex flex-wrap items-baseline justify-between gap-2">
				<a
					href={resolve('/bible/[book]/[chapter]', {
						book: current.book,
						chapter: String(current.chapter)
					})}
					class="font-mono-meta text-xs tracking-wider text-[var(--ink-secondary)] uppercase hover:text-[var(--ink)] hover:underline"
				>
					{current.book}
					{current.chapter}:{current.verse} · NLT
				</a>
				<span class="font-mono-meta text-xs text-[var(--ink-muted)]">
					{formatDurationMs(localElapsedMs)} / {formatDurationMs(current.duration_ms)}
				</span>
			</div>

			<blockquote class="font-serif-verse text-2xl leading-relaxed sm:text-3xl sm:leading-relaxed">
				“{current.text}”
			</blockquote>

			<div class="mt-8 h-[2px] w-full bg-[var(--border)]">
				<div
					class="h-full bg-[var(--ink)] transition-[width] duration-100"
					style:width="{progressPct}%"
				></div>
			</div>

			{#if current.recording}
				{@const rec = current.recording}
				{@const likes = voteOverride?.id === rec.id ? voteOverride.likes : rec.likes}
				{@const dislikes = voteOverride?.id === rec.id ? voteOverride.dislikes : rec.dislikes}
				{@const userVote = voteOverride?.id === rec.id ? voteOverride.userVote : null}
				<div
					class="mt-6 flex flex-col gap-4 border-t border-[var(--border)] pt-5 sm:flex-row sm:items-center sm:justify-between"
				>
					<div class="text-xs text-[var(--ink-secondary)]">
						<span class="text-[var(--ink-muted)]">Read by</span>
						<a
							href={resolve('/users/[id]', { id: rec.reader.id })}
							class="ml-1 font-medium text-[var(--ink)] underline-offset-2 hover:underline"
						>
							{formatReaderLabel(rec.reader)}
						</a>
					</div>

					<VoteBar
						recordingId={rec.id}
						{likes}
						{dislikes}
						{userVote}
						onVoteChange={handleVoteChange}
						onReport={() => (reportingRecordingId = rec.id)}
					/>
				</div>
			{:else}
				<div class="mt-6 flex items-center justify-between border-t border-[var(--border)] pt-5">
					<span class="text-xs text-[var(--ink-muted)]">
						No accepted recording yet for this verse (1s silent advance).
					</span>
					<a
						href="{resolve('/record')}?book={encodeURIComponent(
							current.book
						)}&chapter={current.chapter}&verse={current.verse}"
						class="btn btn-subtle px-2.5 py-1 text-xs"
					>
						Record This Verse
					</a>
				</div>
			{/if}
		</section>
	{:else}
		<div class="card-bw p-10 text-center">
			<p class="text-sm text-[var(--ink-secondary)]">Connecting to the live NLT Bible stream...</p>
		</div>
	{/if}

	{#if statsState.stats}
		{@const s = statsState.stats}
		<section class="border-t border-[var(--border)] pt-6">
			<div class="mb-2 flex items-center justify-between text-xs text-[var(--ink-secondary)]">
				<span class="tracking-wide uppercase">Bible Audio Coverage</span>
				<span class="font-mono-meta">
					{s.recorded_verses.toLocaleString()} / {s.total_verses.toLocaleString()} verses ({coveragePct}%)
				</span>
			</div>
			<div class="h-1 w-full bg-[var(--border)]">
				<div class="h-full bg-[var(--ink)]" style:width="{coveragePct}%"></div>
			</div>
			<div class="mt-4 grid grid-cols-3 gap-4 text-center sm:text-left">
				<div>
					<div class="font-mono-meta text-lg font-semibold">
						{s.total_recordings.toLocaleString()}
					</div>
					<div class="text-xs text-[var(--ink-muted)]">Accepted Recordings</div>
				</div>
				<div>
					<div class="font-mono-meta text-lg font-semibold">
						{s.recorded_verses.toLocaleString()}
					</div>
					<div class="text-xs text-[var(--ink-muted)]">Verses Covered</div>
				</div>
				<div>
					<div class="font-mono-meta text-lg font-semibold">{s.online_users.toLocaleString()}</div>
					<div class="text-xs text-[var(--ink-muted)]">Online Listeners</div>
				</div>
			</div>
		</section>
	{/if}
</div>

<ReportDialog recordingId={reportingRecordingId} onClose={() => (reportingRecordingId = null)} />
