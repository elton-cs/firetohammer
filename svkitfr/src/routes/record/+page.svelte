<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import {
		getRandomUnrecordedVerse,
		getVerse,
		type UnrecordedVerseResponse
	} from '#lib/api/index.ts';
	import AudioRecorder from '#lib/components/AudioRecorder.svelte';

	let targetVerse = $state<UnrecordedVerseResponse | null>(null);
	let loading = $state(true);
	let errorMsg = $state<string | null>(null);

	async function loadRandomUnrecorded() {
		loading = true;
		errorMsg = null;
		try {
			targetVerse = await getRandomUnrecordedVerse();
		} catch (err) {
			targetVerse = null;
			errorMsg = err instanceof Error ? err.message : 'No unrecorded verses available';
		} finally {
			loading = false;
		}
	}

	onMount(async () => {
		const bookParam = page.url.searchParams.get('book');
		const chapterParam = Number(page.url.searchParams.get('chapter'));
		const verseParam = Number(page.url.searchParams.get('verse'));

		if (
			bookParam &&
			Number.isFinite(chapterParam) &&
			Number.isFinite(verseParam) &&
			chapterParam > 0 &&
			verseParam > 0
		) {
			try {
				const v = await getVerse(bookParam, chapterParam, verseParam);
				targetVerse = {
					book: v.book,
					chapter: v.chapter,
					verse: v.verse,
					text: v.text
				};
				loading = false;
				return;
			} catch {
				// Fall back to random unrecorded verse
			}
		}
		await loadRandomUnrecorded();
	});
</script>

<div class="mx-auto max-w-2xl space-y-6">
	<div
		class="flex flex-wrap items-center justify-between gap-4 border-b border-[var(--border)] pb-4"
	>
		<div>
			<h1 class="text-xl font-semibold tracking-tight">Record a Verse</h1>
			<p class="mt-1 text-xs text-[var(--ink-secondary)]">
				Read clearly in English (NLT). Recordings are reviewed before joining the live stream.
			</p>
		</div>
		<button type="button" onclick={loadRandomUnrecorded} class="btn btn-subtle text-xs">
			Next Unrecorded Verse
		</button>
	</div>

	{#if loading}
		<p class="text-sm text-[var(--ink-muted)]">Finding an unrecorded verse...</p>
	{:else if errorMsg}
		<div class="card-bw space-y-3 p-6">
			<p class="text-sm">{errorMsg}</p>
			<a href={resolve('/bible')} class="btn btn-subtle text-xs">Browse NLT Bible</a>
		</div>
	{:else if targetVerse}
		<div class="space-y-6">
			<div class="card-bw p-6">
				<div class="mb-3 flex items-center justify-between">
					<a
						href={resolve('/bible/[book]/[chapter]', {
							book: targetVerse.book,
							chapter: String(targetVerse.chapter)
						})}
						class="font-mono-meta text-xs font-semibold tracking-wider text-[var(--ink-secondary)] uppercase hover:text-[var(--ink)] hover:underline"
					>
						{targetVerse.book}
						{targetVerse.chapter}:{targetVerse.verse} · NLT
					</a>
				</div>
				<blockquote class="font-serif-verse text-xl leading-relaxed sm:text-2xl">
					“{targetVerse.text}”
				</blockquote>
			</div>

			<AudioRecorder
				book={targetVerse.book}
				chapter={targetVerse.chapter}
				verse={targetVerse.verse}
			/>
		</div>
	{/if}
</div>
