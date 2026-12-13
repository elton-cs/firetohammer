<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { getBooks, type BookEntry } from '#lib/api/index.ts';
	import { Card, EmptyState, PageHeader } from '#lib/ui/index.ts';

	let books = $state<BookEntry[]>([]);
	let loading = $state(true);
	let errorMsg = $state<string | null>(null);
	let search = $state('');
	let expandedBook = $state<string | null>('Genesis');

	onMount(async () => {
		try {
			books = await getBooks();
		} catch (err) {
			errorMsg = err instanceof Error ? err.message : 'Failed to load Bible books';
		} finally {
			loading = false;
		}
	});

	const filteredBooks = $derived.by(() => {
		const q = search.trim().toLowerCase();
		if (!q) return books;
		return books.filter((b) => b.book.toLowerCase().includes(q));
	});
</script>

<div class="space-y-6">
	<PageHeader
		title="NLT Bible"
		subtitle="Select a book and chapter to read verses, listen to recordings, or contribute your voice."
	>
		{#snippet actions()}
			<div class="w-full sm:w-64">
				<input
					type="search"
					bind:value={search}
					placeholder="Filter books..."
					class="ui-input ui-input-pill"
					aria-label="Filter Bible books"
				/>
			</div>
		{/snippet}
	</PageHeader>

	{#if loading}
		<EmptyState variant="muted" message="Loading canonical books..." />
	{:else if errorMsg}
		<EmptyState variant="error" message={errorMsg} />
	{:else if filteredBooks.length === 0}
		<EmptyState variant="muted" message={`No books match "${search}".`} />
	{:else}
		<Card padding="none" class="divide-y divide-[var(--border)] overflow-hidden">
			{#each filteredBooks as entry (entry.book)}
				{@const isOpen = expandedBook === entry.book || search.trim().length > 0}
				<div>
					<button
						type="button"
						onclick={() => (expandedBook = expandedBook === entry.book ? null : entry.book)}
						class="flex w-full cursor-pointer items-center justify-between px-5 py-3.5 text-left transition-colors hover:bg-[var(--surface-hover)]"
					>
						<span class="text-sm font-bold">{entry.book}</span>
						<span class="ui-label">
							{entry.chapters.length} chapters
						</span>
					</button>

					{#if isOpen}
						<div
							class="grid grid-cols-6 gap-1.5 border-t border-[var(--border)] bg-[var(--surface)] p-4 sm:grid-cols-10 md:grid-cols-12"
						>
							{#each entry.chapters as verseCount, idx (idx)}
								{@const chapterNum = idx + 1}
								<a
									href={resolve('/bible/[book]/[chapter]', {
										book: entry.book,
										chapter: String(chapterNum)
									})}
									title="{entry.book} {chapterNum} ({verseCount} verses)"
									class="flex h-9 items-center justify-center rounded-full border border-[var(--border-strong)] bg-[var(--bg)] text-xs font-medium transition-colors hover:border-[var(--border-ink)] hover:bg-[var(--inv-bg)] hover:text-[var(--inv-ink)]"
								>
									{chapterNum}
								</a>
							{/each}
						</div>
					{/if}
				</div>
			{/each}
		</Card>
	{/if}
</div>
