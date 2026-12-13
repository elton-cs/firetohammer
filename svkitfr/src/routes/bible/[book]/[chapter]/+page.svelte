<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { getBooks, getChapter, type BookEntry, type ChapterResponse } from '#lib/api/index.ts';
	import { Badge, Button, Card, EmptyState } from '#lib/ui/index.ts';

	const book = $derived(decodeURIComponent(page.params.book ?? ''));
	const chapter = $derived(Number(page.params.chapter ?? '1'));

	let books = $state<BookEntry[]>([]);
	let chapterData = $state<ChapterResponse | null>(null);
	let loading = $state(true);
	let errorMsg = $state<string | null>(null);

	$effect(() => {
		const b = book;
		const ch = chapter;
		if (!b || !Number.isFinite(ch)) return;

		loading = true;
		errorMsg = null;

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
</script>

<div class="space-y-6">
	<div class="grid grid-cols-[1fr_auto_1fr] items-center gap-3 border-b border-[var(--border)] pb-4">
		<div class="justify-self-start">
			<Button variant="subtle" size="sm" href={resolve('/bible')}>
				<svg
					class="h-4 w-4"
					viewBox="0 0 16 16"
					fill="none"
					stroke="currentColor"
					stroke-width="2"
					stroke-linecap="round"
					stroke-linejoin="round"
					aria-hidden="true"
				>
					<path d="m10 4-4 4 4 4" />
				</svg>
				BOOKS
			</Button>
		</div>

		<h1 class="justify-self-center text-center text-xl font-bold tracking-wide uppercase">
			{book}
			{chapter}
		</h1>

		<div class="flex items-center gap-1.5 justify-self-end">
			{#if chapter > 1}
				<Button
					variant="subtle"
					size="sm"
					href={resolve('/bible/[book]/[chapter]', { book, chapter: String(chapter - 1) })}
					ariaLabel={`Previous chapter (${chapter - 1})`}
					title={`Chapter ${chapter - 1}`}
				>
					<svg
						class="h-4 w-4"
						viewBox="0 0 16 16"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						stroke-linecap="round"
						stroke-linejoin="round"
						aria-hidden="true"
					>
						<path d="m10 4-4 4 4 4" />
					</svg>
				</Button>
			{/if}
			{#if totalChapters > 0 && chapter < totalChapters}
				<Button
					variant="subtle"
					size="sm"
					href={resolve('/bible/[book]/[chapter]', { book, chapter: String(chapter + 1) })}
					ariaLabel={`Next chapter (${chapter + 1})`}
					title={`Chapter ${chapter + 1}`}
				>
					<svg
						class="h-4 w-4"
						viewBox="0 0 16 16"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						stroke-linecap="round"
						stroke-linejoin="round"
						aria-hidden="true"
					>
						<path d="m6 4 4 4-4 4" />
					</svg>
				</Button>
			{/if}
		</div>
	</div>

	{#if loading}
		<EmptyState variant="muted" message={`Loading ${book} ${chapter}...`} />
	{:else if errorMsg}
		<EmptyState variant="error" message={errorMsg} />
	{:else if chapterData}
		<Card padding="none" class="divide-y divide-[var(--border)] overflow-hidden">
			{#each chapterData.verses as item (item.verse)}
				<!-- eslint-disable svelte/no-navigation-without-resolve -->
				<a
					href="{resolve('/record')}?book={encodeURIComponent(
						book
					)}&chapter={chapter}&verse={item.verse}"
					class="flex w-full items-start gap-4 px-4 py-3.5 text-left transition-colors hover:bg-[var(--surface-hover)]"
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
				</a>
				<!-- eslint-enable svelte/no-navigation-without-resolve -->
			{/each}
		</Card>
	{/if}
</div>
