<script lang="ts">
	import { onMount } from 'svelte';
	import { ChevronDown, Search } from '@lucide/svelte';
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

			<label class="input w-full sm:w-64">
				<Search class="h-4 w-4 text-base-content/50" strokeWidth={2.25} aria-hidden="true" />
				<input
					type="search"
					bind:value={search}
					placeholder="Search book..."
					aria-label="Search Bible books"
				/>
			</label>
		</div>

		{#if filteredBooks.length === 0}
			<EmptyState message="No books match your search." />
		{:else}
			<Card elevated padding="none" class="divide-y divide-base-300 overflow-hidden">
				<div class="flex items-center justify-between bg-base-200/70 px-5 py-3">
					<span class="text-xs font-extrabold tracking-wider text-base-content/60 uppercase">
						Books
					</span>
					<span class="text-xs font-extrabold tracking-wider text-base-content/60 uppercase">
						Chapters
					</span>
				</div>
				{#each filteredBooks as entry (entry.book)}
					{@const isOpen = expandedBook === entry.book}
					<div>
						<button
							type="button"
							aria-expanded={isOpen}
							onclick={() => (expandedBook = expandedBook === entry.book ? null : entry.book)}
							class="flex w-full cursor-pointer items-center justify-between px-5 py-3.5 text-left transition-colors hover:bg-base-200/60"
						>
							<span class="text-sm font-extrabold">{entry.book}</span>
							<span class="flex items-center gap-2">
								<Badge variant={isOpen ? 'fire' : 'muted'}>{entry.chapters.length}</Badge>
								<ChevronDown
									class="h-4 w-4 text-base-content/55 transition-transform duration-150 {isOpen
										? 'rotate-180'
										: ''}"
									strokeWidth={2.25}
									aria-hidden="true"
								/>
							</span>
						</button>

						{#if isOpen}
							<div
								class="grid grid-cols-5 gap-2 border-t border-base-300 bg-base-200/50 p-4 sm:grid-cols-8 md:grid-cols-12"
							>
								{#each entry.chapters as verseCount, idx (idx)}
									{@const chapterNum = idx + 1}
									<a
										href={resolve('/read/[book]/[chapter]', {
											book: entry.book,
											chapter: String(chapterNum)
										})}
										title="{entry.book} {chapterNum} ({verseCount} verses)"
										class="btn h-10 border-base-300 bg-base-100 text-xs font-extrabold btn-sm hover:border-secondary hover:bg-secondary hover:text-secondary-content"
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
