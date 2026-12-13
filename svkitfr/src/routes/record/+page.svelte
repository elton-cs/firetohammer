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
	import { Button, Card, EmptyState, PageHeader } from '#lib/ui/index.ts';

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
	<PageHeader
		title="Record a Verse"
		subtitle="Read clearly in English (NLT). Recordings are reviewed before joining the live stream."
	>
		{#snippet actions()}
			<Button variant="subtle" size="xs" onclick={loadRandomUnrecorded}>
				Next Unrecorded Verse
			</Button>
		{/snippet}
	</PageHeader>

	{#if loading}
		<EmptyState variant="muted" message="Finding an unrecorded verse..." />
	{:else if errorMsg}
		<EmptyState
			variant="error"
			message={errorMsg}
			actionLabel="Browse NLT Bible"
			actionHref={resolve('/bible')}
		/>
	{:else if targetVerse}
		<div class="space-y-6">
			<Card padding="lg">
				<div class="mb-3 flex items-center justify-between">
					<a
						href={resolve('/bible/[book]/[chapter]', {
							book: targetVerse.book,
							chapter: String(targetVerse.chapter)
						})}
						class="ui-label hover:text-[var(--ink)] hover:underline"
					>
						{targetVerse.book}
						{targetVerse.chapter}:{targetVerse.verse} · NLT
					</a>
				</div>
				<blockquote class="ui-verse">
					“{targetVerse.text}”
				</blockquote>
			</Card>

			<AudioRecorder
				book={targetVerse.book}
				chapter={targetVerse.chapter}
				verse={targetVerse.verse}
			/>
		</div>
	{/if}
</div>
