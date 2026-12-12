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
	import { formatDateShort, formatReaderLabel } from '#lib/utils/format.ts';

	const LIMIT = 20;

	let sort = $state<FeedSort>('newest');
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
	}

	function handleVoteChange(res: VoteResponse) {
		items = items.map((item) =>
			item.id === res.id
				? { ...item, likes: res.likes, dislikes: res.dislikes, user_vote: res.user_vote }
				: item
		);
	}
</script>

<div class="space-y-6">
	<div class="flex flex-wrap items-end justify-between gap-4 border-b border-[var(--border)] pb-4">
		<div>
			<h1 class="text-xl font-semibold tracking-tight">Pending Feed</h1>
			<p class="mt-1 text-xs text-[var(--ink-secondary)]">
				Listen to pending submissions and vote or report before admin review.
			</p>
		</div>

		<div class="flex items-center gap-1">
			<button
				type="button"
				onclick={() => changeSort('newest')}
				class="btn px-3 py-1 text-xs {sort === 'newest' ? 'btn-primary' : 'btn-subtle'}"
			>
				Newest
			</button>
			<button
				type="button"
				onclick={() => changeSort('most_liked')}
				class="btn px-3 py-1 text-xs {sort === 'most_liked' ? 'btn-primary' : 'btn-subtle'}"
			>
				Most Liked
			</button>
		</div>
	</div>

	{#if loading}
		<p class="text-sm text-[var(--ink-muted)]">Loading pending recordings...</p>
	{:else if errorMsg}
		<p class="border border-[var(--border-strong)] p-4 text-sm">{errorMsg}</p>
	{:else if items.length === 0}
		<div class="card-bw p-8 text-center">
			<p class="text-sm text-[var(--ink-secondary)]">
				No pending recordings in the feed right now.
			</p>
		</div>
	{:else}
		<div class="space-y-4">
			{#each items as item (item.id)}
				<article class="card-bw space-y-3 p-5">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<a
							href={resolve('/bible/[book]/[chapter]', {
								book: item.book,
								chapter: String(item.chapter)
							})}
							class="font-mono-meta text-xs font-semibold tracking-wider uppercase hover:underline"
						>
							{item.book}
							{item.chapter}:{item.verse}
						</a>
						<span class="font-mono-meta text-xs text-[var(--ink-muted)]">
							{formatDateShort(item.created_at)}
						</span>
					</div>

					<p class="font-serif-verse text-base leading-relaxed">“{item.text}”</p>

					<AudioPlayer src={item.audio_url} durationMs={item.duration_ms} compact />

					<div
						class="flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border)] pt-3"
					>
						<div class="text-xs text-[var(--ink-secondary)]">
							Read by
							<a
								href={resolve('/users/[id]', { id: item.reader.id })}
								class="ml-1 font-medium text-[var(--ink)] underline-offset-2 hover:underline"
							>
								{formatReaderLabel(item.reader)}
							</a>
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
				</article>
			{/each}
		</div>

		<Pagination {total} limit={LIMIT} {offset} onPageChange={(next: number) => (offset = next)} />
	{/if}
</div>

<ReportDialog
	recordingId={reportingId}
	onClose={() => (reportingId = null)}
	onReported={() => void loadFeed()}
/>
