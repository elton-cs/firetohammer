<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { getBooks, type BookEntry } from '#lib/api/index.ts';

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
	<div
		class="flex flex-col justify-between gap-4 border-b border-[var(--border)] pb-4 sm:flex-row sm:items-end"
	>
		<div>
			<h1 class="text-xl font-semibold tracking-tight">NLT Bible</h1>
			<p class="mt-1 text-xs text-[var(--ink-secondary)]">
				Select a book and chapter to read verses, listen to recordings, or contribute your voice.
			</p>
		</div>
		<div class="w-full sm:w-64">
			<input
				type="search"
				bind:value={search}
				placeholder="Filter books..."
				class="input-bw"
				aria-label="Filter Bible books"
			/>
		</div>
	</div>

	{#if loading}
		<p class="text-sm text-[var(--ink-muted)]">Loading canonical books...</p>
	{:else if errorMsg}
		<p class="border border-[var(--border-strong)] p-4 text-sm">{errorMsg}</p>
	{:else if filteredBooks.length === 0}
		<p class="text-sm text-[var(--ink-muted)]">No books match "{search}".</p>
	{:else}
		<div class="divide-y divide-[var(--border)] border border-[var(--border)]">
			{#each filteredBooks as entry (entry.book)}
				{@const isOpen = expandedBook === entry.book || search.trim().length > 0}
				<div>
					<button
						type="button"
						onclick={() => (expandedBook = expandedBook === entry.book ? null : entry.book)}
						class="flex w-full cursor-pointer items-center justify-between px-4 py-3 text-left transition-colors hover:bg-[var(--surface-hover)]"
					>
						<span class="text-sm font-medium">{entry.book}</span>
						<span class="font-mono-meta text-xs text-[var(--ink-muted)]">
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
									class="font-mono-meta flex h-9 items-center justify-center border border-[var(--border)] bg-[var(--bg)] text-xs transition-colors hover:border-[var(--border-strong)] hover:bg-[var(--inv-bg)] hover:text-[var(--inv-ink)]"
								>
									{chapterNum}
								</a>
							{/each}
						</div>
					{/if}
				</div>
			{/each}
		</div>
	{/if}
</div>
