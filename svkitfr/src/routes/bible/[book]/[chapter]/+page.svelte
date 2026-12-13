<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import {
		getBooks,
		getChapter,
		getProfileVerseStats,
		getRandomVerseRecording,
		getVerse,
		type BookEntry,
		type ChapterResponse,
		type ProfileVerseStatsResponse,
		type RandomRecordingResponse,
		type VerseResponse,
		type VoteResponse
	} from '#lib/api/index.ts';
	import AudioPlayer from '#lib/components/AudioPlayer.svelte';
	import ReportDialog from '#lib/components/ReportDialog.svelte';
	import VoteBar from '#lib/components/VoteBar.svelte';
	import { authState } from '#lib/state/auth.svelte.ts';
	import { Badge, Button, Card, EmptyState, PageHeader, StatMetric } from '#lib/ui/index.ts';
	import { formatReaderLabel } from '#lib/utils/format.ts';

	const book = $derived(decodeURIComponent(page.params.book ?? ''));
	const chapter = $derived(Number(page.params.chapter ?? '1'));

	let books = $state<BookEntry[]>([]);
	let chapterData = $state<ChapterResponse | null>(null);
	let loading = $state(true);
	let errorMsg = $state<string | null>(null);

	// Selected verse inspector state
	let selectedVerseNum = $state<number | null>(null);
	let verseDetail = $state<VerseResponse | null>(null);
	let verseStats = $state<ProfileVerseStatsResponse | null>(null);
	let randomRec = $state<RandomRecordingResponse | null>(null);
	let inspectorLoading = $state(false);
	let randomRecError = $state<string | null>(null);
	let reportingId = $state<string | null>(null);

	$effect(() => {
		const b = book;
		const ch = chapter;
		if (!b || !Number.isFinite(ch)) return;

		loading = true;
		errorMsg = null;
		selectedVerseNum = null;
		verseDetail = null;
		randomRec = null;

		void (async () => {
			try {
				const [chRes, booksRes] = await Promise.all([
					getChapter(b, ch),
					books.length ? Promise.resolve(books) : getBooks()
				]);
				chapterData = chRes;
				books = booksRes;
			} catch (err) {
				errorMsg = err instanceof Error ? err.message : 'Failed to load chapter';
				chapterData = null;
			} finally {
				loading = false;
			}
		})();
	});

	const currentBookEntry = $derived(books.find((b) => b.book === book) ?? null);
	const totalChapters = $derived(currentBookEntry?.chapters.length ?? 0);

	async function inspectVerse(verseNum: number) {
		selectedVerseNum = verseNum;
		inspectorLoading = true;
		randomRec = null;
		randomRecError = null;
		verseStats = null;

		try {
			const detail = await getVerse(book, chapter, verseNum);
			verseDetail = detail;

			const tasks: Promise<void>[] = [];
			if (detail.recording_count > 0) {
				tasks.push(
					getRandomVerseRecording(book, chapter, verseNum)
						.then((rec) => {
							randomRec = rec;
						})
						.catch((err) => {
							randomRecError = err instanceof Error ? err.message : 'No accepted recordings';
						})
				);
			}
			if (authState.user) {
				tasks.push(
					getProfileVerseStats(book, chapter, verseNum)
						.then((st) => {
							verseStats = st;
						})
						.catch(() => {
							verseStats = null;
						})
				);
			}
			await Promise.all(tasks);
		} catch (err) {
			randomRecError = err instanceof Error ? err.message : 'Failed to load verse';
		} finally {
			inspectorLoading = false;
		}
	}

	async function loadAnotherRandom() {
		if (!selectedVerseNum) return;
		randomRecError = null;
		try {
			randomRec = await getRandomVerseRecording(book, chapter, selectedVerseNum);
		} catch (err) {
			randomRecError = err instanceof Error ? err.message : 'No accepted recordings';
		}
	}

	function handleVoteChange(res: VoteResponse) {
		if (randomRec && randomRec.id === res.id) {
			randomRec = {
				...randomRec,
				likes: res.likes,
				dislikes: res.dislikes,
				user_vote: res.user_vote
			};
		}
	}
</script>

<div class="space-y-6">
	<PageHeader title={`${book} ${chapter}`} backHref={resolve('/bible')} backLabel="← Books">
		{#snippet actions()}
			{#if chapter > 1}
				<Button
					variant="subtle"
					size="xs"
					href={resolve('/bible/[book]/[chapter]', { book, chapter: String(chapter - 1) })}
				>
					← Ch {chapter - 1}
				</Button>
			{/if}
			{#if totalChapters > 0 && chapter < totalChapters}
				<Button
					variant="subtle"
					size="xs"
					href={resolve('/bible/[book]/[chapter]', { book, chapter: String(chapter + 1) })}
				>
					Ch {chapter + 1} →
				</Button>
			{/if}
		{/snippet}
	</PageHeader>

	{#if loading}
		<EmptyState variant="muted" message={`Loading ${book} ${chapter}...`} />
	{:else if errorMsg}
		<EmptyState variant="error" message={errorMsg} />
	{:else if chapterData}
		<div class="grid gap-8 lg:grid-cols-[1fr_360px]">
			<Card padding="none" class="divide-y divide-[var(--border)] overflow-hidden">
				{#each chapterData.verses as item (item.verse)}
					{@const selected = selectedVerseNum === item.verse}
					<button
						type="button"
						onclick={() => inspectVerse(item.verse)}
						class="flex w-full cursor-pointer items-start gap-4 px-4 py-3.5 text-left transition-colors {selected
							? 'bg-[var(--surface-hover)]'
							: 'hover:bg-[var(--surface)]'}"
					>
						<span class="mt-0.5 w-7 shrink-0 text-xs font-bold text-[var(--ink-muted)]">
							{item.verse}
						</span>
						<span class="flex-1 text-base leading-relaxed font-medium">
							{item.text}
						</span>
						<Badge variant={item.recording_count > 0 ? 'solid' : 'muted'} class="shrink-0">
							{item.recording_count}
						</Badge>
					</button>
				{/each}
			</Card>

			<aside class="lg:sticky lg:top-20 lg:self-start">
				<Card padding="md">
					{#if selectedVerseNum === null}
						<p class="text-xs leading-relaxed text-[var(--ink-muted)]">
							Select any verse on the left to inspect its accepted recordings, your personal stats,
							or record it.
						</p>
					{:else if inspectorLoading}
						<p class="text-xs text-[var(--ink-muted)]">Loading verse details...</p>
					{:else if verseDetail}
						<div class="space-y-4">
							<div class="flex items-center justify-between border-b border-[var(--border)] pb-3">
								<span class="ui-label font-bold text-[var(--ink)]">
									{verseDetail.book}
									{verseDetail.chapter}:{verseDetail.verse}
								</span>
								<Badge variant="outline">
									{verseDetail.recording_count} accepted
								</Badge>
							</div>

							<p class="text-sm leading-relaxed text-[var(--ink-secondary)]">
								“{verseDetail.text}”
							</p>

							{#if verseStats}
								<div
									class="grid grid-cols-2 gap-3 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-3"
								>
									<StatMetric value={verseStats.recording_count} label="Your Submissions" />
									<StatMetric value={verseStats.listen_count} label="Your Live Listens" />
								</div>
							{/if}

							{#if randomRec}
								<div class="space-y-3 border-t border-[var(--border)] pt-4">
									<div class="flex items-center justify-between">
										<span class="ui-label">Accepted Recording</span>
										{#if verseDetail.recording_count > 1}
											<Button variant="subtle" size="xs" onclick={loadAnotherRandom}>
												Another
											</Button>
										{/if}
									</div>

									<AudioPlayer
										src={randomRec.audio_url}
										durationMs={randomRec.duration_ms}
										compact
									/>

									<div class="text-xs text-[var(--ink-secondary)]">
										Read by
										<a
											href={resolve('/users/[id]', { id: randomRec.reader.id })}
											class="ml-1 font-medium text-[var(--ink)] underline-offset-2 hover:underline"
										>
											{formatReaderLabel(randomRec.reader)}
										</a>
									</div>

									<VoteBar
										recordingId={randomRec.id}
										likes={randomRec.likes}
										dislikes={randomRec.dislikes}
										userVote={randomRec.user_vote}
										onVoteChange={handleVoteChange}
										onReport={() => (reportingId = randomRec?.id ?? null)}
									/>
								</div>
							{:else if randomRecError}
								<p class="text-xs text-[var(--ink-muted)]">{randomRecError}</p>
							{:else}
								<p class="text-xs text-[var(--ink-muted)]">No accepted recordings yet.</p>
							{/if}

							<div class="border-t border-[var(--border)] pt-4">
								<Button
									variant="primary"
									size="sm"
									href="{resolve('/record')}?book={encodeURIComponent(
										verseDetail.book
									)}&chapter={verseDetail.chapter}&verse={verseDetail.verse}"
									class="w-full"
								>
									Record This Verse
								</Button>
							</div>
						</div>
					{/if}
				</Card>
			</aside>
		</div>
	{/if}
</div>

<ReportDialog recordingId={reportingId} onClose={() => (reportingId = null)} />
