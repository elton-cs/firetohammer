<script lang="ts">
	import { onMount } from 'svelte';
	import { slide } from 'svelte/transition';
	import { Check, Circle, Pause, Play, RotateCcw, Square, X } from '@lucide/svelte';
	import { page } from '$app/state';
	import {
		createVerseStreamSource,
		getBooks,
		getProfileVerseStats,
		getRandomUnrecordedVerse,
		getVerse,
		uploadRecording,
		type BookEntry,
		type ProfileVerseStatsResponse,
		type StreamVersePayload
	} from '#lib/api/index.ts';
	import { authState } from '#lib/state/auth.svelte.ts';
	import { gamificationState } from '#lib/state/gamification.svelte.ts';
	import { Button, Card, Field, Modal, StatBadge } from '#lib/ui/index.ts';
	import { formatDurationMs } from '#lib/utils/format.ts';

	const MAX_DURATION_MS = 60_000;
	const MAX_BYTES = 5 * 1024 * 1024;
	const FALLBACK_BOOK: BookEntry = { book: 'Genesis', chapters: [31] };

	// --- Verse selection & picker state -------------------------------------
	let catalog = $state<BookEntry[]>([]);
	let ready = $state(false);
	let selectedBookName = $state('Genesis');
	let selectedChapter = $state(1);
	let selectedVerse = $state(1);
	let verseText = $state('Loading\u2026');
	let recordingsCount = $state<number | null>(null);
	let verseListenCount = $state<number | null>(null);
	let userVerseStats = $state<ProfileVerseStatsResponse | null>(null);
	let userStatsSeq = 0;

	const selectedBook = $derived(
		catalog.find((b) => b.book === selectedBookName) ?? catalog[0] ?? FALLBACK_BOOK
	);

	let pickerOpen = $state(false);
	let bookSelectEl = $state<HTMLSelectElement | null>(null);
	let draftBookName = $state('Genesis');
	let draftChapter = $state(1);
	let draftVerse = $state(1);
	let verseTextBeforePicker = '';
	let verseTextSeq = 0;

	const draftBook = $derived(
		catalog.find((b) => b.book === draftBookName) ?? catalog[0] ?? FALLBACK_BOOK
	);
	const draftChapterOptions = $derived(
		Array.from({ length: draftBook.chapters.length }, (_, i) => i + 1)
	);
	const draftVerseOptions = $derived(
		Array.from({ length: draftBook.chapters[draftChapter - 1] ?? 0 }, (_, i) => i + 1)
	);

	const displayedBookName = $derived(pickerOpen ? draftBook.book : selectedBook.book);
	const displayedChapter = $derived(pickerOpen ? draftChapter : selectedChapter);
	const displayedVerseNumber = $derived(pickerOpen ? draftVerse : selectedVerse);
	const isLongVerse = $derived(verseText.length > 220);
	const verseTextClass = $derived.by(() => {
		if (pickerOpen && isLongVerse) return 'text-sm leading-normal sm:text-base sm:leading-relaxed';
		if (pickerOpen) return 'text-base leading-relaxed sm:text-xl';
		if (isLongVerse) return 'text-base leading-relaxed sm:text-xl';
		return 'ui-verse';
	});

	$effect(() => {
		if (!pickerOpen) return;
		const timeout = setTimeout(() => bookSelectEl?.focus(), 150);
		return () => clearTimeout(timeout);
	});

	async function loadUserVerseStats(book: string, chapter: number, verse: number) {
		if (!authState.user) {
			userVerseStats = null;
			return;
		}
		const seq = ++userStatsSeq;
		try {
			const res = await getProfileVerseStats(book, chapter, verse);
			if (seq === userStatsSeq) userVerseStats = res;
		} catch {
			if (seq === userStatsSeq) userVerseStats = null;
		}
	}

	$effect(() => {
		if (!ready) return;
		if (!authState.user) {
			userVerseStats = null;
			return;
		}
		void loadUserVerseStats(displayedBookName, displayedChapter, displayedVerseNumber);
	});

	async function loadVerseDetails(book: string, chapter: number, verse: number) {
		const seq = ++verseTextSeq;
		try {
			const res = await getVerse(book, chapter, verse);
			if (seq !== verseTextSeq) return;
			verseText = res.text;
			recordingsCount = res.recording_count;
			verseListenCount = res.listen_count;
		} catch {
			// Keep previous verse text if lookup fails.
		}
	}

	function getCurrentListenVerse(timeoutMs = 2500): Promise<StreamVersePayload | null> {
		return new Promise((resolve) => {
			const source = createVerseStreamSource();
			const timer = setTimeout(() => {
				source.close();
				resolve(null);
			}, timeoutMs);

			source.onmessage = (event: MessageEvent<string>) => {
				clearTimeout(timer);
				source.close();
				try {
					resolve(JSON.parse(event.data) as StreamVersePayload);
				} catch {
					resolve(null);
				}
			};

			source.onerror = () => {
				clearTimeout(timer);
				source.close();
				resolve(null);
			};
		});
	}

	async function loadInitial() {
		const bookParam = page.url.searchParams.get('book');
		const chapterParam = Number(page.url.searchParams.get('chapter'));
		const verseParam = Number(page.url.searchParams.get('verse'));

		try {
			catalog = await getBooks();
		} catch {
			catalog = [FALLBACK_BOOK];
		}

		if (
			bookParam &&
			Number.isFinite(chapterParam) &&
			Number.isFinite(verseParam) &&
			chapterParam > 0 &&
			verseParam > 0
		) {
			try {
				const v = await getVerse(bookParam, chapterParam, verseParam);
				selectedBookName = v.book;
				selectedChapter = v.chapter;
				selectedVerse = v.verse;
				verseText = v.text;
				recordingsCount = v.recording_count;
				verseListenCount = v.listen_count;
				ready = true;
				return;
			} catch {
				// Fall back to the currently playing Listen verse.
			}
		}

		const liveVerse = await getCurrentListenVerse();
		if (liveVerse) {
			selectedBookName = liveVerse.book;
			selectedChapter = liveVerse.chapter;
			selectedVerse = liveVerse.verse;
			verseText = liveVerse.text;
			void loadVerseDetails(liveVerse.book, liveVerse.chapter, liveVerse.verse);
			ready = true;
			return;
		}

		try {
			const v = await getRandomUnrecordedVerse();
			selectedBookName = v.book;
			selectedChapter = v.chapter;
			selectedVerse = v.verse;
			verseText = v.text;
			recordingsCount = 0;
			verseListenCount = null;
			void loadVerseDetails(v.book, v.chapter, v.verse);
		} catch {
			const first = catalog[0] ?? FALLBACK_BOOK;
			selectedBookName = first.book;
			selectedChapter = 1;
			selectedVerse = 1;
			await loadVerseDetails(first.book, 1, 1);
		} finally {
			ready = true;
		}
	}

	function openVersePicker() {
		if (pickerOpen) {
			cancelVersePicker();
			return;
		}
		if (!ready || recState === 'recording' || confirmOpen) return;
		draftBookName = selectedBook.book;
		draftChapter = selectedChapter;
		draftVerse = selectedVerse;
		verseTextBeforePicker = verseText;
		pickerOpen = true;
	}

	function cancelVersePicker() {
		if (!pickerOpen) return;
		pickerOpen = false;
		verseTextSeq += 1;
		if (verseTextBeforePicker) verseText = verseTextBeforePicker;
	}

	function confirmVersePicker() {
		if (!pickerOpen) return;
		pickerOpen = false;
		const changed =
			draftBookName !== selectedBookName ||
			draftChapter !== selectedChapter ||
			draftVerse !== selectedVerse;
		if (!changed) return;
		selectedBookName = draftBookName;
		selectedChapter = draftChapter;
		selectedVerse = draftVerse;
		clearDraft();
		message = '';
		void loadVerseDetails(selectedBookName, selectedChapter, selectedVerse);
	}

	function onDraftBookChange(e: Event) {
		draftBookName = (e.currentTarget as HTMLSelectElement).value;
		draftChapter = 1;
		draftVerse = 1;
		void loadVerseDetails(draftBookName, draftChapter, draftVerse);
	}

	function onDraftChapterChange(e: Event) {
		draftChapter = Number((e.currentTarget as HTMLSelectElement).value);
		draftVerse = 1;
		void loadVerseDetails(draftBookName, draftChapter, draftVerse);
	}

	function onDraftVerseChange(e: Event) {
		draftVerse = Number((e.currentTarget as HTMLSelectElement).value);
		void loadVerseDetails(draftBookName, draftChapter, draftVerse);
	}

	let randomizing = $state(false);

	async function randomizeDraft() {
		if (!pickerOpen || randomizing || recState === 'recording') return;
		randomizing = true;
		try {
			const v = await getRandomUnrecordedVerse();
			if (!pickerOpen) return;
			draftBookName = v.book;
			draftChapter = v.chapter;
			draftVerse = v.verse;
			verseText = v.text;
			void loadVerseDetails(v.book, v.chapter, v.verse);
		} catch {
			// Keep current draft selection if no unrecorded verse is returned.
		} finally {
			randomizing = false;
		}
	}

	function onPickerKeydown(e: KeyboardEvent) {
		if (confirmOpen) {
			if (e.key === 'Escape') {
				e.preventDefault();
				closeConfirmModal();
			}
			return;
		}
		if (!pickerOpen) return;
		if (e.key === 'Escape') {
			e.preventDefault();
			cancelVersePicker();
		} else if (e.key === 'Enter') {
			e.preventDefault();
			confirmVersePicker();
		}
	}

	// --- Recording & playback -----------------------------------------------
	type RecState = 'idle' | 'recording' | 'recorded';

	let recState = $state<RecState>('idle');
	let elapsedMs = $state(0);
	let draftBlob = $state<Blob | null>(null);
	let draftUrl = $state<string | null>(null);
	let isPlaying = $state(false);
	let confirmOpen = $state(false);
	let submitting = $state(false);
	let message = $state('');

	let mediaStream: MediaStream | null = null;
	let mediaRecorder: MediaRecorder | null = null;
	let chunks: Blob[] = [];
	let timer: ReturnType<typeof setInterval> | null = null;
	let audioEl = $state<HTMLAudioElement | null>(null);

	const statusLine = $derived(
		recState === 'recording'
			? `${formatDurationMs(elapsedMs)} / 01:00`
			: recState === 'recorded' && !submitting
				? `Recorded — ${formatDurationMs(elapsedMs)}`
				: submitting
					? 'Uploading…'
					: message
	);

	function stopTimer() {
		if (timer) {
			clearInterval(timer);
			timer = null;
		}
	}

	function cleanupMedia() {
		stopTimer();
		if (mediaStream) {
			for (const track of mediaStream.getTracks()) track.stop();
			mediaStream = null;
		}
		mediaRecorder = null;
	}

	function revokePreview() {
		if (draftUrl) {
			URL.revokeObjectURL(draftUrl);
			draftUrl = null;
		}
	}

	function clearDraft() {
		if (audioEl) {
			audioEl.pause();
			audioEl.removeAttribute('src');
			audioEl.load();
		}
		isPlaying = false;
		revokePreview();
		draftBlob = null;
		elapsedMs = 0;
		recState = 'idle';
	}

	function pickMimeType(): string {
		if (typeof MediaRecorder === 'undefined') return '';
		for (const type of ['audio/webm;codecs=opus', 'audio/webm']) {
			if (MediaRecorder.isTypeSupported(type)) return type;
		}
		return '';
	}

	async function startRecording() {
		if (!authState.user) {
			authState.openModal('login');
			return;
		}
		if (pickerOpen) cancelVersePicker();
		clearDraft();
		message = '';

		try {
			if (!navigator.mediaDevices?.getUserMedia) {
				message = 'Microphone recording is not supported in this browser.';
				return;
			}
			const mimeType = pickMimeType();
			if (!mimeType) {
				message = 'This browser does not support audio/webm recording.';
				return;
			}

			mediaStream = await navigator.mediaDevices.getUserMedia({ audio: true });
			chunks = [];
			mediaRecorder = new MediaRecorder(mediaStream, { mimeType });
			mediaRecorder.ondataavailable = (e) => {
				if (e.data.size > 0) chunks.push(e.data);
			};
			mediaRecorder.onstop = () => {
				const blob = new Blob(chunks, { type: 'audio/webm' });
				cleanupMedia();
				if (blob.size > MAX_BYTES) {
					recState = 'idle';
					message = 'Recording exceeds the 5 MB limit. Please record a shorter clip.';
					return;
				}
				draftBlob = blob;
				draftUrl = URL.createObjectURL(blob);
				if (audioEl) {
					audioEl.src = draftUrl;
					audioEl.load();
				}
				recState = 'recorded';
			};

			mediaRecorder.start(250);
			recState = 'recording';
			elapsedMs = 0;
			const startedAt = Date.now();
			timer = setInterval(() => {
				elapsedMs = Date.now() - startedAt;
				if (elapsedMs >= MAX_DURATION_MS) stopRecording();
			}, 100);
		} catch (err) {
			cleanupMedia();
			recState = 'idle';
			message = err instanceof Error ? err.message : 'Microphone access denied.';
		}
	}

	function stopRecording() {
		if (mediaRecorder && mediaRecorder.state !== 'inactive') {
			mediaRecorder.stop();
		}
	}

	function toggleRecord() {
		if (recState === 'recording') stopRecording();
		else void startRecording();
	}

	function rerecord() {
		if (submitting) return;
		clearDraft();
		message = '';
	}

	function togglePlay() {
		if (!audioEl || !draftUrl) return;
		if (audioEl.paused) void audioEl.play().catch(() => {});
		else audioEl.pause();
	}

	function requestSubmit() {
		if (!authState.user) {
			authState.openModal('login');
			return;
		}
		if (!draftBlob || submitting) return;
		if (audioEl && !audioEl.paused) audioEl.pause();
		confirmOpen = true;
	}

	function closeConfirmModal() {
		if (submitting) return;
		confirmOpen = false;
	}

	async function submit() {
		if (!authState.user) {
			confirmOpen = false;
			authState.openModal('login');
			return;
		}
		if (!draftBlob || submitting) return;
		submitting = true;
		message = '';
		const wasUnrecorded = recordingsCount === 0;
		try {
			await uploadRecording(selectedBookName, selectedChapter, selectedVerse, draftBlob);
			const ref = `${selectedBookName.toUpperCase()} ${selectedChapter}:${selectedVerse}`;
			confirmOpen = false;
			clearDraft();
			message = `Recording submitted — ${ref}`;
			gamificationState.recordSubmission(wasUnrecorded);
			void loadVerseDetails(selectedBookName, selectedChapter, selectedVerse);
			void loadUserVerseStats(selectedBookName, selectedChapter, selectedVerse);
		} catch (err) {
			confirmOpen = false;
			message = err instanceof Error ? err.message : 'Could not submit the recording.';
		} finally {
			submitting = false;
		}
	}

	onMount(() => {
		void loadInitial();
		return () => {
			cleanupMedia();
			revokePreview();
		};
	});
</script>

<svelte:head>
	<title>
		{selectedBook.book.toUpperCase()}
		{selectedChapter}:{selectedVerse}
	</title>
</svelte:head>

<svelte:window onkeydown={onPickerKeydown} />

<div class="flex min-h-0 flex-1 flex-col gap-3">
	<!-- Top Fixed Verse Reference -->
	<div class="flex min-h-8 shrink-0 justify-center">
		<button
			type="button"
			onclick={openVersePicker}
			disabled={!ready || recState === 'recording'}
			class="btn border-base-300 bg-base-100 text-xs font-extrabold tracking-wider uppercase btn-sm hover:border-secondary hover:text-secondary"
			aria-haspopup="dialog"
			aria-expanded={pickerOpen}
			title="Change verse"
		>
			{displayedBookName}
			{displayedChapter}:{displayedVerseNumber}
		</button>
	</div>

	<div class="flex min-h-0 flex-1 items-center justify-center py-2">
		<div class="max-h-full w-full overflow-y-auto px-1 py-2 text-center">
			<button
				type="button"
				onclick={openVersePicker}
				disabled={!ready || recState === 'recording'}
				class="block w-full cursor-pointer pb-1 disabled:cursor-not-allowed"
				aria-haspopup="dialog"
				aria-expanded={pickerOpen}
				title="Change verse"
			>
				<span class="mx-auto block max-w-3xl font-bold text-base-content {verseTextClass}">
					{verseText}
				</span>
			</button>
		</div>
	</div>

	{#if pickerOpen}
		<div class="shrink-0 px-1 py-1" transition:slide={{ duration: 200 }}>
			<Card elevated padding="sm" class="relative mx-auto w-full max-w-md shadow-lg">
				<div role="dialog" aria-label="Choose verse">
					<div class="mb-3 flex items-center justify-between border-b border-base-300 pb-2">
						<h2 class="text-xs font-extrabold tracking-wide uppercase sm:text-sm">Choose Verse</h2>
						<Button
							variant="ghost"
							size="xs"
							circle
							onclick={cancelVersePicker}
							ariaLabel="Cancel"
							title="Cancel"
						>
							<X class="h-3.5 w-3.5" strokeWidth={2.5} aria-hidden="true" />
						</Button>
					</div>

					<div class="flex flex-col gap-3">
						<Field id="picker-book" label="Book">
							<select
								id="picker-book"
								bind:this={bookSelectEl}
								value={draftBookName}
								onchange={onDraftBookChange}
								disabled={recState === 'recording'}
								class="select w-full font-bold uppercase"
							>
								{#each catalog as entry (entry.book)}
									<option value={entry.book}>{entry.book}</option>
								{/each}
							</select>
						</Field>

						<div class="grid grid-cols-2 gap-3">
							<Field id="picker-chapter" label="Chapter">
								<select
									id="picker-chapter"
									value={draftChapter}
									onchange={onDraftChapterChange}
									disabled={recState === 'recording'}
									class="select w-full font-bold"
								>
									{#each draftChapterOptions as ch (ch)}
										<option value={ch}>{ch}</option>
									{/each}
								</select>
							</Field>

							<Field id="picker-verse" label="Verse">
								<select
									id="picker-verse"
									value={draftVerse}
									onchange={onDraftVerseChange}
									disabled={recState === 'recording'}
									class="select w-full font-bold"
								>
									{#each draftVerseOptions as v (v)}
										<option value={v}>{v}</option>
									{/each}
								</select>
							</Field>
						</div>

						<div class="flex gap-3 pt-1">
							<Button
								variant="outline"
								size="sm"
								onclick={randomizeDraft}
								disabled={randomizing || recState === 'recording'}
								ariaLabel="Randomize verse"
								class="flex-1 text-xs uppercase"
							>
								{randomizing ? 'Randomizing…' : 'Randomize'}
							</Button>
							<Button
								variant="primary"
								size="sm"
								onclick={confirmVersePicker}
								ariaLabel="Confirm verse"
								title="Confirm"
								class="flex-1"
							>
								<Check class="h-5 w-5" strokeWidth={2.75} aria-hidden="true" />
							</Button>
						</div>
					</div>
				</div>
			</Card>
		</div>
	{/if}

	<footer
		class="-mx-4 flex shrink-0 flex-col items-center px-4 pt-2 pb-[calc(1rem+env(safe-area-inset-bottom))] sm:-mx-6 sm:px-6 sm:pb-[calc(1.25rem+env(safe-area-inset-bottom))]"
	>
		{#if statusLine}
			<p class="mb-3 text-center text-xs font-bold text-base-content/65 tabular-nums sm:text-sm">
				{statusLine}
			</p>
		{/if}

		<div
			class="grid min-h-12 w-full grid-cols-[auto_minmax(0,1fr)_minmax(9.5rem,2fr)_minmax(0,1fr)_auto] items-center gap-1 sm:gap-3"
		>
			<div class="shrink-0">
				<StatBadge
					icon="listeners"
					value={userVerseStats ? userVerseStats.listen_count : null}
					total={verseListenCount}
					title="Listens"
				/>
			</div>

			<div class="pointer-events-none invisible min-w-0" aria-hidden="true"></div>

			<div class="flex min-w-0 items-center justify-center gap-1.5 sm:gap-2">
				{#if recState !== 'recorded'}
					<Button
						variant="danger"
						size="md"
						onclick={toggleRecord}
						ariaLabel={recState === 'recording' ? 'Stop recording' : 'Record'}
						title={recState === 'recording' ? 'Stop recording' : 'Record'}
						class="min-w-0 flex-1 uppercase {recState === 'recording' ? 'animate-pulse' : ''}"
					>
						{#if recState === 'recording'}
							<Square
								class="h-3.5 w-3.5 shrink-0"
								fill="currentColor"
								strokeWidth={2}
								aria-hidden="true"
							/>
							<span>Stop</span>
						{:else}
							<Circle
								class="h-3.5 w-3.5 shrink-0"
								fill="currentColor"
								strokeWidth={2}
								aria-hidden="true"
							/>
							<span>Record</span>
						{/if}
					</Button>
				{:else}
					<Button
						variant="outline"
						size="md"
						square
						onclick={rerecord}
						disabled={!draftBlob || submitting}
						ariaLabel="Re-record"
						title="Re-record"
					>
						<RotateCcw class="h-4 w-4 sm:h-5 sm:w-5" strokeWidth={2.25} aria-hidden="true" />
					</Button>

					<Button
						variant="outline"
						size="md"
						square
						onclick={togglePlay}
						disabled={!draftBlob || submitting}
						ariaLabel={isPlaying ? 'Pause recording' : 'Play recording'}
						title={isPlaying ? 'Pause' : 'Play'}
					>
						{#if isPlaying}
							<Pause
								class="h-4 w-4 sm:h-5 sm:w-5"
								fill="currentColor"
								strokeWidth={2}
								aria-hidden="true"
							/>
						{:else}
							<Play
								class="h-4 w-4 sm:h-5 sm:w-5"
								fill="currentColor"
								strokeWidth={2}
								aria-hidden="true"
							/>
						{/if}
					</Button>

					<Button
						variant="primary"
						size="md"
						onclick={requestSubmit}
						disabled={!draftBlob || submitting}
						ariaLabel={submitting ? 'Submitting' : 'Submit recording'}
						title={submitting ? 'Submitting…' : 'Submit'}
						class="min-w-0 flex-1 uppercase {submitting ? 'animate-pulse' : ''}"
					>
						<Check class="h-4 w-4 shrink-0 sm:h-5 sm:w-5" strokeWidth={2.75} aria-hidden="true" />
						<span class="hidden sm:inline">{submitting ? 'Submitting…' : 'Submit'}</span>
					</Button>
				{/if}
			</div>

			<div class="pointer-events-none invisible min-w-0" aria-hidden="true"></div>

			<div class="shrink-0">
				<StatBadge
					icon="our-fires"
					value={userVerseStats ? userVerseStats.recording_count : null}
					total={recordingsCount}
					flip
					title="Fires"
				/>
			</div>
		</div>
	</footer>

	<audio
		bind:this={audioEl}
		preload="metadata"
		class="hidden"
		onplay={() => (isPlaying = true)}
		onpause={() => (isPlaying = false)}
		onended={() => (isPlaying = false)}
	></audio>

	<Modal
		open={confirmOpen}
		onClose={closeConfirmModal}
		showClose={false}
		ariaLabel="Confirm recording submission"
		title="Confirm Recording?"
	>
		<div class="space-y-4">
			<p class="text-sm font-semibold text-base-content sm:text-base">
				Submit your recording of
				<span class="font-extrabold uppercase">
					{selectedBook.book}
					{selectedChapter}:{selectedVerse}
				</span>
				({formatDurationMs(elapsedMs)})?
			</p>

			<blockquote
				class="alert block space-y-1.5 alert-soft text-sm font-bold alert-error sm:text-base"
			>
				<p class="italic">
					&ldquo;And I tell you this, you must give an account on judgment day for every idle word
					you speak.&rdquo;
				</p>
				<footer class="text-xs font-extrabold not-italic sm:text-sm">
					&mdash; Matthew 12:36 (NLT)
				</footer>
			</blockquote>

			<div class="flex gap-3 pt-2">
				<Button
					variant="subtle"
					size="md"
					onclick={closeConfirmModal}
					disabled={submitting}
					class="flex-1 uppercase"
				>
					Back
				</Button>
				<Button
					variant="primary"
					size="md"
					onclick={submit}
					disabled={submitting}
					class="flex-1 uppercase"
				>
					{submitting ? 'Submitting…' : 'Confirm'}
				</Button>
			</div>
		</div>
	</Modal>
</div>
