<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		getRecordingsFeed,
		type FeedRecordingItem,
		type FeedSort,
		type VoteResponse
	} from '#lib/api/index.ts';
	import AudioPlayer from '#lib/components/AudioPlayer.svelte';
	import Pagination from '#lib/components/Pagination.svelte';
	import ReportDialog from '#lib/components/ReportDialog.svelte';
	import VoteBar from '#lib/components/VoteBar.svelte';
	import { gamificationState } from '#lib/state/gamification.svelte.ts';
	import { Badge, Card, EmptyState, SegmentedNav } from '#lib/ui/index.ts';
	import { formatDateShort, formatReaderLabel } from '#lib/utils/format.ts';

	const LIMIT = 20;
	const SORT_STORAGE_KEY = 'feed_sort';

	function getInitialSort(): FeedSort {
		if (typeof localStorage === 'undefined') return 'newest';
		const saved = localStorage.getItem(SORT_STORAGE_KEY);
		if (saved === 'newest' || saved === 'popular' || saved === 'random') {
			return saved;
		}
		return 'newest';
	}

	let sort = $state<FeedSort>(getInitialSort());
	let offset = $state(0);
	let items = $state<FeedRecordingItem[]>([]);
	let total = $state(0);
	let loading = $state(true);
	let errorMsg = $state<string | null>(null);
	let reportingId = $state<string | null>(null);

	async function loadFeed() {
		loading = true;
		errorMsg = null;
		try {
			const res = await getRecordingsFeed({ limit: LIMIT, offset, sort });
			items = res.items;
			total = res.total;
		} catch (err) {
			errorMsg = err instanceof Error ? err.message : 'Failed to load feed';
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		void sort;
		void offset;
		void loadFeed();
	});

	function changeSort(nextSort: FeedSort) {
		if (sort === nextSort) return;
		sort = nextSort;
		offset = 0;
		if (typeof localStorage !== 'undefined') {
			localStorage.setItem(SORT_STORAGE_KEY, nextSort);
		}
	}

	function handleVoteChange(res: VoteResponse) {
		const prev = items.find((i) => i.id === res.id);
		if (res.user_vote && prev?.user_vote !== res.user_vote) {
			gamificationState.recordVote();
		}
		items = items.map((item) =>
			item.id === res.id
				? { ...item, likes: res.likes, dislikes: res.dislikes, user_vote: res.user_vote }
				: item
		);
	}
</script>

<div class="space-y-6 pb-20">
	<Card padding="sm" class="flex flex-wrap items-center justify-between gap-3 bg-[var(--surface)]">
		<div>
			<div class="flex items-center gap-2">
				<h1 class="text-base font-extrabold tracking-wide uppercase">Community Guide</h1>
				<Badge variant="brand">+5 XP per vote</Badge>
			</div>
			<p class="mt-1 text-xs font-semibold text-[var(--ink-muted)]">
				Listen to community recordings and vote to verify accuracy and encourage fellow readers.
			</p>
		</div>
	</Card>

	{#if loading}
		<EmptyState variant="muted" message="Loading community recordings..." />
	{:else if errorMsg}
		<EmptyState variant="error" message={errorMsg} />
	{:else if items.length === 0}
		<EmptyState message="No recordings in the feed right now." />
	{:else}
		<div class="space-y-4">
			{#each items as item (item.id)}
				<Card elevated padding="md" class="space-y-3">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<a
							href={resolve('/read/[book]/[chapter]', {
								book: item.book,
								chapter: String(item.chapter)
							})}
							class="inline-flex items-center gap-1.5 rounded-xl border-2 border-[var(--border)] bg-[var(--surface)] px-3 py-1 text-xs font-extrabold tracking-wide text-[var(--ink)] uppercase transition-colors hover:border-[var(--sky)] hover:text-[var(--sky)]"
						>
							📖 {item.book}
							{item.chapter}:{item.verse}
						</a>
						<span class="text-xs font-bold text-[var(--ink-muted)]">
							{formatDateShort(item.created_at)}
						</span>
					</div>

					<p class="text-base leading-relaxed font-bold">“{item.text}”</p>

					<AudioPlayer src={item.audio_url} durationMs={item.duration_ms} compact />

					<div
						class="flex flex-wrap items-center justify-between gap-3 border-t-2 border-[var(--border)] pt-3"
					>
						<div class="flex items-center gap-2 text-xs font-semibold text-[var(--ink-secondary)]">
							<span
								class="flex h-7 w-7 items-center justify-center rounded-full bg-[var(--sky)] text-xs font-extrabold text-white"
								aria-hidden="true"
							>
								{(item.reader.name?.trim()?.[0] ?? 'R').toUpperCase()}
							</span>
							<span>
								Read by
								<a
									href={resolve('/users/[id]', { id: item.reader.id })}
									class="ml-1 font-extrabold text-[var(--ink)] underline-offset-2 hover:text-[var(--sky)] hover:underline"
								>
									{formatReaderLabel(item.reader)}
								</a>
							</span>
						</div>

						<VoteBar
							recordingId={item.id}
							likes={item.likes}
							dislikes={item.dislikes}
							userVote={item.user_vote}
							onVoteChange={handleVoteChange}
							onReport={() => (reportingId = item.id)}
						/>
					</div>
				</Card>
			{/each}
		</div>

		<Pagination {total} limit={LIMIT} {offset} onPageChange={(next: number) => (offset = next)} />
	{/if}
</div>

<div class="pointer-events-none fixed inset-x-0 bottom-5 z-30 flex justify-center px-4">
	<SegmentedNav
		items={[
			{ id: 'newest', label: 'NEWEST' },
			{ id: 'popular', label: 'POPULAR' },
			{ id: 'random', label: 'RANDOM' }
		]}
		activeId={sort}
		onSelect={(id) => changeSort(id as FeedSort)}
		ariaLabel="Sort recordings"
		class="pointer-events-auto shadow-lg"
	/>
</div>

<ReportDialog
	recordingId={reportingId}
	onClose={() => (reportingId = null)}
	onReported={() => void loadFeed()}
/>
