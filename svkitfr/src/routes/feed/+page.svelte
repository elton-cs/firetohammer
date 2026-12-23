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
	import { authState } from '#lib/state/auth.svelte.ts';
	import { gamificationState } from '#lib/state/gamification.svelte.ts';
	import { Card, EmptyState, SegmentedNav } from '#lib/ui/index.ts';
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
	function handleReport(recordingId: string) {
		if (!authState.user) {
			authState.openModal('login');
			return;
		}
		reportingId = recordingId;
	}
</script>

<div class="space-y-6 pb-24">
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
					<!-- Row 1: User (title) & Date across full width -->
					<div class="flex flex-wrap items-center justify-between gap-x-3 gap-y-1">
						<a
							href={resolve('/users/[id]', { id: item.reader.id })}
							class="flex min-w-0 items-center gap-2.5 text-sm font-extrabold text-base-content transition-colors hover:text-info"
						>
							<span class="avatar avatar-placeholder shrink-0" aria-hidden="true">
								<span
									class="flex h-7 w-7 items-center justify-center rounded-field bg-info text-xs font-extrabold text-info-content"
								>
									{(item.reader.name?.trim()?.[0] ?? 'R').toUpperCase()}
								</span>
							</span>
							<span class="min-w-0 truncate">
								{formatReaderLabel(item.reader)}
							</span>
						</a>
						<span class="shrink-0 text-xs font-bold text-base-content/55">
							{formatDateShort(item.created_at)}
						</span>
					</div>

					<!-- Row 2: Verse + Text (left) | Thumbs Up & Down (right) -->
					<div class="flex items-start gap-3 sm:gap-4">
						<div class="min-w-0 flex-1 space-y-1.5">
							<div>
								<a
									href={resolve('/read/[book]/[chapter]', {
										book: item.book,
										chapter: String(item.chapter)
									})}
									class="btn border-base-300 bg-base-200 font-extrabold tracking-wider uppercase btn-xs hover:border-secondary hover:text-secondary"
								>
									{item.book}
									{item.chapter}:{item.verse}
								</a>
							</div>
							<p class="ui-quote text-base leading-relaxed font-bold text-base-content">
								“{item.text}”
							</p>
						</div>

						<div class="shrink-0">
							<VoteBar
								orientation="vertical"
								recordingId={item.id}
								likes={item.likes}
								dislikes={item.dislikes}
								userVote={item.user_vote}
								onVoteChange={handleVoteChange}
							/>
						</div>
					</div>

					<!-- Row 3: Full-width Audio Player -->
					<AudioPlayer src={item.audio_url} durationMs={item.duration_ms} compact />

					<!-- Row 4: Report Abuse Link -->
					<div class="flex justify-end">
						<button
							type="button"
							onclick={() => handleReport(item.id)}
							class="link text-[11px] leading-none font-semibold whitespace-nowrap text-base-content/55 transition-colors hover:text-error"
						>
							Report abuse?
						</button>
					</div>
				</Card>
			{/each}
		</div>

		<Pagination {total} limit={LIMIT} {offset} onPageChange={(next: number) => (offset = next)} />
	{/if}
</div>

<div
	class="pointer-events-none fixed inset-x-0 bottom-[calc(1rem+env(safe-area-inset-bottom))] z-30 flex justify-center px-4"
>
	<SegmentedNav
		items={[
			{ id: 'newest', label: 'NEWEST' },
			{ id: 'popular', label: 'POPULAR' },
			{ id: 'random', label: 'RANDOM' }
		]}
		activeId={sort}
		onSelect={(id) => changeSort(id as FeedSort)}
		ariaLabel="Sort recordings"
		class="pointer-events-auto bg-base-100/95 shadow-lg backdrop-blur"
	/>
</div>

<ReportDialog
	recordingId={reportingId}
	onClose={() => (reportingId = null)}
	onReported={() => void loadFeed()}
/>
