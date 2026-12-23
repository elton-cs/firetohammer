<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { getBooks, type BookEntry } from '#lib/api/index.ts';
	import { Badge, Card, EmptyState, SegmentedNav } from '#lib/ui/index.ts';

	type TestamentFilter = 'all' | 'ot' | 'nt';

	let books = $state<BookEntry[]>([]);
	let loading = $state(true);
	let errorMsg = $state<string | null>(null);
	let expandedBook = $state<string | null>(null);
	let search = $state('');
	let testament = $state<TestamentFilter>('all');

	const filteredBooks = $derived.by(() => {
		const q = search.trim().toLowerCase();
		return books.filter((entry, idx) => {
			if (testament === 'ot' && idx >= 39) return false;
			if (testament === 'nt' && idx < 39) return false;
			if (q && !entry.book.toLowerCase().includes(q)) return false;
			return true;
		});
	});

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
	<div class="space-y-4">
		<div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
			<SegmentedNav
				size="sm"
				items={[
					{ id: 'all', label: 'All (66)' },
					{ id: 'ot', label: 'Old (39)' },
					{ id: 'nt', label: 'New (27)' }
				]}
				activeId={testament}
				onSelect={(id) => (testament = id as TestamentFilter)}
				ariaLabel="Filter by testament"
				class="w-full sm:w-auto"
			/>

			<div class="w-full sm:w-64">
				<input
					type="search"
					bind:value={search}
					placeholder="Search book..."
					aria-label="Search Bible books"
					class="ui-input"
				/>
			</div>
		</div>

		{#if filteredBooks.length === 0}
			<EmptyState message="No books match your search." />
		{:else}
			<Card elevated padding="none" class="divide-y-2 divide-[var(--border)] overflow-hidden">
				<div class="flex items-center justify-between bg-[var(--surface)] px-5 py-3">
					<span class="ui-label">Books</span>
					<span class="ui-label">Chapters</span>
				</div>
				{#each filteredBooks as entry (entry.book)}
					{@const isOpen = expandedBook === entry.book}
					<div>
						<button
							type="button"
							aria-expanded={isOpen}
							onclick={() => (expandedBook = expandedBook === entry.book ? null : entry.book)}
							class="flex w-full cursor-pointer items-center justify-between px-5 py-3.5 text-left transition-colors hover:bg-[var(--surface-hover)]"
						>
							<span class="text-sm font-extrabold">{entry.book}</span>
							<span class="flex items-center gap-2">
								<Badge variant={isOpen ? 'fire' : 'muted'}>{entry.chapters.length}</Badge>
								<svg
									class="h-4 w-4 text-[var(--ink-muted)] transition-transform duration-150 {isOpen
										? 'rotate-180'
										: ''}"
									viewBox="0 0 16 16"
									fill="none"
									stroke="currentColor"
									stroke-width="2.25"
									stroke-linecap="round"
									stroke-linejoin="round"
									aria-hidden="true"
								>
									<path d="m4 6 4 4 4-4" />
								</svg>
							</span>
						</button>

						{#if isOpen}
							<div
								class="grid grid-cols-5 gap-2 border-t-2 border-[var(--border)] bg-[var(--surface)] p-4 sm:grid-cols-8 md:grid-cols-12"
							>
								{#each entry.chapters as verseCount, idx (idx)}
									{@const chapterNum = idx + 1}
									<a
										href={resolve('/read/[book]/[chapter]', {
											book: entry.book,
											chapter: String(chapterNum)
										})}
										title="{entry.book} {chapterNum} ({verseCount} verses)"
										class="duo-press flex h-10 items-center justify-center rounded-xl border-2 border-b-4 border-[var(--border-strong)] bg-[var(--bg)] text-xs font-extrabold transition-colors hover:border-[var(--fire)] hover:bg-[var(--fire-soft)] hover:text-[var(--fire-lip)] active:translate-y-[2px] active:border-b-2 dark:hover:text-[var(--fire)]"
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
{/if}
