<script lang="ts">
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
	<div class="space-y-3 border-b border-[var(--border)] pb-4">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<h1 class="text-xl font-extrabold tracking-wide uppercase sm:text-2xl">
				📖 {book}
				{chapter}
			</h1>
			{#if chapterData}
				<Badge variant={chapterLitCount === chapterTotalVerses ? 'brand' : 'fire'}>
					🔥 {chapterLitCount}/{chapterTotalVerses} verses lit ({chapterLitPct}%)
				</Badge>
			{/if}
		</div>
		{#if chapterData}
			<div class="ui-progress-track !h-3">
				<div class="ui-progress-fill !bg-[var(--fire)]" style:width="{chapterLitPct}%"></div>
			</div>
		{/if}
	</div>

	{#if loading}
		<EmptyState variant="muted" message={`Loading ${book} ${chapter}...`} />
	{:else if errorMsg}
		<EmptyState variant="error" message={errorMsg} />
	{:else if chapterData}
		<Card elevated padding="none" class="divide-y divide-[var(--border)] overflow-hidden">
			{#each chapterData.verses as item (item.verse)}
				<!-- eslint-disable svelte/no-navigation-without-resolve -->
				<a
					href="{resolve('/record')}?book={encodeURIComponent(
						book
					)}&chapter={chapter}&verse={item.verse}"
					class="ui-verse-row flex w-full items-start gap-3 px-4 py-3.5 text-left transition-colors hover:bg-[var(--surface-hover)] sm:px-5"
				>
					<span
						class="ui-verse-num mt-0.5 flex h-6 w-7 shrink-0 items-center justify-center rounded-[var(--radius-ui)] border border-[var(--border)] bg-[var(--bg)] text-xs font-extrabold text-[var(--ink-muted)] tabular-nums"
					>
						{item.verse}
					</span>
					<span class="ui-landing-quote min-w-0 flex-1 text-base leading-relaxed font-semibold">
						{item.text}
					</span>
					{#if item.recording_count > 0}
						<Badge variant="fire" class="mt-0.5 shrink-0">🔥 {item.recording_count}</Badge>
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
		class="ui-floating-nav ui-nav pointer-events-auto inline-grid auto-cols-fr grid-flow-col items-center gap-1 rounded-[var(--radius-ui)] border border-[var(--border)] bg-[var(--bg)] p-1 shadow-md"
	>
		{#if prevTarget}
			<a
				href={resolve('/read/[book]/[chapter]', {
					book: prevTarget.book,
					chapter: String(prevTarget.chapter)
				})}
				aria-label={`Previous chapter (${prevTarget.book} ${prevTarget.chapter})`}
				title={`${prevTarget.book} ${prevTarget.chapter}`}
				class="ui-nav-item inline-flex min-w-0 items-center justify-center gap-1 rounded-[var(--radius-ui)] border border-transparent px-3 py-2 text-center text-xs font-extrabold whitespace-nowrap text-[var(--ink-muted)] transition-[background-color,color,border-color,box-shadow] hover:bg-[var(--surface-hover)] hover:text-[var(--ink)] sm:px-4 sm:text-sm"
			>
				<svg
					class="h-4 w-4 shrink-0"
					viewBox="0 0 16 16"
					fill="none"
					stroke="currentColor"
					stroke-width="2.5"
					stroke-linecap="round"
					stroke-linejoin="round"
					aria-hidden="true"
				>
					<path d="m10 4-4 4 4 4" />
				</svg>
				PREV
			</a>
		{/if}
		<a
			href={resolve('/read')}
			class="ui-nav-item inline-flex min-w-0 items-center justify-center rounded-[var(--radius-ui)] border border-transparent px-3 py-2 text-center text-xs font-extrabold whitespace-nowrap text-[var(--ink-muted)] transition-[background-color,color,border-color,box-shadow] hover:bg-[var(--surface-hover)] hover:text-[var(--ink)] sm:px-4 sm:text-sm"
		>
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
				class="ui-nav-item inline-flex min-w-0 items-center justify-center gap-1 rounded-[var(--radius-ui)] border border-transparent px-3 py-2 text-center text-xs font-extrabold whitespace-nowrap text-[var(--ink-muted)] transition-[background-color,color,border-color,box-shadow] hover:bg-[var(--surface-hover)] hover:text-[var(--ink)] sm:px-4 sm:text-sm"
			>
				NEXT
				<svg
					class="h-4 w-4 shrink-0"
					viewBox="0 0 16 16"
					fill="none"
					stroke="currentColor"
					stroke-width="2.5"
					stroke-linecap="round"
					stroke-linejoin="round"
					aria-hidden="true"
				>
					<path d="m6 4 4 4-4 4" />
				</svg>
			</a>
		{/if}
	</nav>
</div>
