<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { getBooks, type BookEntry } from '#lib/api/index.ts';
	import { Card, EmptyState } from '#lib/ui/index.ts';

	let books = $state<BookEntry[]>([]);
	let loading = $state(true);
	let errorMsg = $state<string | null>(null);
	let expandedBook = $state<string | null>(null);

	onMount(async () => {
		try {
			books = await getBooks();
		} catch (err) {
			errorMsg = err instanceof Error ? err.message : 'Failed to load Bible books';
		} finally {
			loading = false;
		}
	});
</script>

{#if loading}
	<EmptyState variant="muted" message="Loading canonical books..." />
{:else if errorMsg}
	<EmptyState variant="error" message={errorMsg} />
{:else}
	<Card padding="none" class="divide-y divide-[var(--border)] overflow-hidden">
		<div class="flex items-center justify-between bg-[var(--surface)] px-5 py-2.5">
			<span class="ui-label">Books</span>
			<span class="ui-label">Chapters</span>
		</div>
		{#each books as entry (entry.book)}
			{@const isOpen = expandedBook === entry.book}
			<div>
				<button
					type="button"
					onclick={() => (expandedBook = expandedBook === entry.book ? null : entry.book)}
					class="flex w-full cursor-pointer items-center justify-between px-5 py-3.5 text-left transition-colors hover:bg-[var(--surface-hover)]"
				>
					<span class="text-sm font-bold">{entry.book}</span>
					<span class="ui-label">
						{entry.chapters.length}
					</span>
				</button>

				{#if isOpen}
					<div
						class="grid grid-cols-6 gap-1.5 border-t border-[var(--border)] bg-[var(--surface)] p-4 sm:grid-cols-10 md:grid-cols-12"
					>
						{#each entry.chapters as verseCount, idx (idx)}
							{@const chapterNum = idx + 1}
							<a
								href={resolve('/read/[book]/[chapter]', {
									book: entry.book,
									chapter: String(chapterNum)
								})}
								title="{entry.book} {chapterNum} ({verseCount} verses)"
								class="flex h-9 items-center justify-center rounded-lg border border-[var(--border-strong)] bg-[var(--bg)] text-xs font-medium transition-colors hover:border-[var(--border-ink)] hover:bg-[var(--inv-bg)] hover:text-[var(--inv-ink)]"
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
