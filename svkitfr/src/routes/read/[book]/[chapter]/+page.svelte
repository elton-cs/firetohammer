<script lang="ts">
	import { ChevronLeft, ChevronRight } from '@lucide/svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { getBooks, getChapter, type BookEntry, type ChapterResponse } from '#lib/api/index.ts';
	import { Badge, Card, EmptyState } from '#lib/ui/index.ts';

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

	const currentBookIndex = $derived(books.findIndex((b) => b.book === book));
	const currentBookEntry = $derived(currentBookIndex >= 0 ? books[currentBookIndex] : null);
	const totalChapters = $derived(currentBookEntry?.chapters.length ?? 0);

	const prevTarget = $derived.by(() => {
		if (books.length === 0 || currentBookIndex === -1) return null;
		if (chapter > 1) return { book, chapter: chapter - 1 };
		const prevBook = books[(currentBookIndex - 1 + books.length) % books.length];
		return { book: prevBook.book, chapter: prevBook.chapters.length };
	});

	const nextTarget = $derived.by(() => {
		if (books.length === 0 || currentBookIndex === -1 || totalChapters === 0) return null;
		if (chapter < totalChapters) return { book, chapter: chapter + 1 };
		const nextBook = books[(currentBookIndex + 1) % books.length];
		return { book: nextBook.book, chapter: 1 };
	});

	const chapterLitCount = $derived(
		chapterData ? chapterData.verses.filter((v) => v.recording_count > 0).length : 0
	);
	const chapterTotalVerses = $derived(chapterData ? chapterData.verses.length : 0);
	const chapterLitPct = $derived(
		chapterTotalVerses > 0 ? Math.round((chapterLitCount / chapterTotalVerses) * 100) : 0
	);

	function handleKeydown(e: KeyboardEvent) {
		if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
		const target = e.target as HTMLElement | null;
		if (
			target &&
			(target.tagName === 'INPUT' ||
				target.tagName === 'TEXTAREA' ||
				target.tagName === 'SELECT' ||
				target.isContentEditable)
		) {
			return;
		}
		if (e.key === 'ArrowLeft' && prevTarget) {
			e.preventDefault();
			void goto(
				resolve('/read/[book]/[chapter]', {
					book: prevTarget.book,
					chapter: String(prevTarget.chapter)
				})
			);
		} else if (e.key === 'ArrowRight' && nextTarget) {
			e.preventDefault();
			void goto(
				resolve('/read/[book]/[chapter]', {
					book: nextTarget.book,
					chapter: String(nextTarget.chapter)
				})
			);
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="space-y-6 pb-24">
	<div class="space-y-3 border-b border-base-300 pb-4">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<h1 class="text-xl font-extrabold tracking-wide uppercase sm:text-2xl">
				{book}
				{chapter}
			</h1>
			{#if chapterData}
				<Badge variant={chapterLitCount === chapterTotalVerses ? 'brand' : 'fire'}>
					{chapterLitCount}/{chapterTotalVerses} verses lit ({chapterLitPct}%)
				</Badge>
			{/if}
		</div>
		{#if chapterData}
			<progress class="progress h-3 w-full progress-secondary" value={chapterLitPct} max="100"
			></progress>
		{/if}
	</div>

	{#if loading}
		<EmptyState variant="muted" message={`Loading ${book} ${chapter}...`} />
	{:else if errorMsg}
		<EmptyState variant="error" message={errorMsg} />
	{:else if chapterData}
		<Card elevated padding="none" class="divide-y divide-base-300 overflow-hidden">
			{#each chapterData.verses as item (item.verse)}
				<!-- eslint-disable svelte/no-navigation-without-resolve -->
				<a
					href="{resolve('/record')}?book={encodeURIComponent(
						book
					)}&chapter={chapter}&verse={item.verse}"
					class="flex w-full items-start gap-3 px-4 py-3.5 text-left transition-colors hover:bg-base-200/70 sm:px-5"
				>
					<span
						class="mt-0.5 badge h-6 min-w-7 shrink-0 border-base-300 bg-base-200 badge-sm font-extrabold text-base-content/70 tabular-nums"
					>
						{item.verse}
					</span>
					<span class="ui-quote min-w-0 flex-1 text-base leading-relaxed font-semibold">
						{item.text}
					</span>
					{#if item.recording_count > 0}
						<Badge variant="fire" class="mt-0.5 shrink-0">
							{item.recording_count}
							{item.recording_count === 1 ? 'fire' : 'fires'}
						</Badge>
					{/if}
				</a>
				<!-- eslint-enable svelte/no-navigation-without-resolve -->
			{/each}
		</Card>
	{/if}
</div>

<div
	class="pointer-events-none fixed inset-x-0 bottom-[calc(1rem+env(safe-area-inset-bottom))] z-30 flex justify-center px-4"
>
	<nav
		aria-label="Chapter navigation"
		class="pointer-events-auto join border border-base-300 bg-base-100/95 shadow-lg backdrop-blur"
	>
		{#if prevTarget}
			<a
				href={resolve('/read/[book]/[chapter]', {
					book: prevTarget.book,
					chapter: String(prevTarget.chapter)
				})}
				aria-label={`Previous chapter (${prevTarget.book} ${prevTarget.chapter})`}
				title={`${prevTarget.book} ${prevTarget.chapter}`}
				class="btn join-item btn-ghost font-extrabold btn-sm sm:btn-md"
			>
				<ChevronLeft class="h-4 w-4 shrink-0" strokeWidth={2.5} aria-hidden="true" />
				PREV
			</a>
		{/if}
		<a href={resolve('/read')} class="btn join-item btn-ghost font-extrabold btn-sm sm:btn-md">
			BOOKS
		</a>
		{#if nextTarget}
			<a
				href={resolve('/read/[book]/[chapter]', {
					book: nextTarget.book,
					chapter: String(nextTarget.chapter)
				})}
				aria-label={`Next chapter (${nextTarget.book} ${nextTarget.chapter})`}
				title={`${nextTarget.book} ${nextTarget.chapter}`}
				class="btn join-item btn-ghost font-extrabold btn-sm sm:btn-md"
			>
				NEXT
				<ChevronRight class="h-4 w-4 shrink-0" strokeWidth={2.5} aria-hidden="true" />
			</a>
		{/if}
	</nav>
</div>
