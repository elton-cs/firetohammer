<script lang="ts">
	import { ChevronDown } from '@lucide/svelte';
	import { resolve } from '$app/paths';
	import {
		acceptRecording,
		deleteRecording,
		dismissRecordingReports,
		getAdminStreamRange,
		getAdminStreamTiming,
		getBooks,
		listAdminRecordings,
		listAdminReports,
		rejectRecording,
		updateAdminStreamRange,
		updateAdminStreamTiming,
		type AdminRecordingItem,
		type AdminRecordingSort,
		type AdminReportItem,
		type BookEntry,
		type RecordingStatus,
		type StreamRangeMode,
		type StreamRangeResponse,
		type StreamTimingConfig,
		type StreamTimingMode
	} from '#lib/api/index.ts';
	import AudioPlayer from '#lib/components/AudioPlayer.svelte';
	import Pagination from '#lib/components/Pagination.svelte';
	import { authState } from '#lib/state/auth.svelte.ts';
	import {
		Badge,
		Button,
		Card,
		EmptyState,
		Field,
		Modal,
		PageHeader,
		SegmentedNav
	} from '#lib/ui/index.ts';
	import { formatDateShort } from '#lib/utils/format.ts';

	const LIMIT = 20;

	let activeTab = $state<'recordings' | 'reports' | 'live'>('recordings');

	// Recordings tab state
	let status = $state<RecordingStatus>('pending');
	let sort = $state<AdminRecordingSort>('oldest');
	let minLikes = $state('');
	let minDislikes = $state('');
	let minReports = $state('');
	let recOffset = $state(0);
	let recordings = $state<AdminRecordingItem[]>([]);
	let recTotal = $state(0);
	let recLoading = $state(false);
	let recError = $state<string | null>(null);

	// Rejection reason & delete confirmation modal/state
	let rejectingId = $state<string | null>(null);
	let rejectReason = $state('');
	let deletingTarget = $state<{ id: string; label: string } | null>(null);
	let actionBusyId = $state<string | null>(null);

	// Reports tab state
	let repOffset = $state(0);
	let reports = $state<AdminReportItem[]>([]);
	let repTotal = $state(0);
	let repLoading = $state(false);
	let repError = $state<string | null>(null);

	// Live feed tab state
	let catalog = $state<BookEntry[]>([]);
	let streamRange = $state<StreamRangeResponse | null>(null);
	let liveLoading = $state(false);
	let liveSaving = $state(false);
	let liveError = $state<string | null>(null);
	let liveSuccess = $state<string | null>(null);
	let draftMode = $state<StreamRangeMode>('full');
	let startBook = $state('Genesis');
	let startChapter = $state(1);
	let endBook = $state('Genesis');
	let endChapter = $state(1);

	let streamTiming = $state<StreamTimingConfig | null>(null);
	let draftTimingMode = $state<StreamTimingMode>('wpm');
	let draftWpm = $state(120);
	let draftFixedSeconds = $state(1);
	let timingSaving = $state(false);
	let timingError = $state<string | null>(null);
	let timingSuccess = $state<string | null>(null);
	let expandedLiveSection = $state<'mode' | 'pacing' | null>(null);

	const startBookEntry = $derived(catalog.find((b) => b.book === startBook) ?? catalog[0]);
	const startChapterOptions = $derived(
		startBookEntry ? Array.from({ length: startBookEntry.chapters.length }, (_, i) => i + 1) : []
	);

	const endBookEntry = $derived(catalog.find((b) => b.book === endBook) ?? catalog[0]);
	const endChapterOptions = $derived(
		endBookEntry ? Array.from({ length: endBookEntry.chapters.length }, (_, i) => i + 1) : []
	);

	function chapterLinearIndex(book: string, chapter: number): number | null {
		let idx = 0;
		for (const b of catalog) {
			if (b.book === book) {
				if (chapter < 1 || chapter > b.chapters.length) return null;
				return idx + (chapter - 1);
			}
			idx += b.chapters.length;
		}
		return null;
	}

	const draftCounts = $derived.by(() => {
		if (catalog.length === 0) return null;
		if (draftMode === 'full') {
			return {
				chapters: catalog.reduce((sum, b) => sum + b.chapters.length, 0),
				verses: catalog.reduce((sum, b) => sum + b.chapters.reduce((s, v) => s + v, 0), 0)
			};
		}
		const sIdx = chapterLinearIndex(startBook, startChapter);
		const eIdx = chapterLinearIndex(endBook, endChapter);
		if (sIdx === null || eIdx === null || sIdx > eIdx) return null;
		let verses = 0;
		let cur = 0;
		for (const b of catalog) {
			for (const count of b.chapters) {
				if (cur >= sIdx && cur <= eIdx) verses += count;
				cur += 1;
			}
		}
		return {
			chapters: eIdx - sIdx + 1,
			verses
		};
	});

	const draftRangeInvalid = $derived(
		draftMode === 'range' && catalog.length > 0 && draftCounts === null
	);

	function parseOptionalNonNegInt(raw: string): number | undefined {
		const trimmed = raw.trim();
		if (!trimmed) return undefined;
		const n = Number(trimmed);
		return Number.isInteger(n) && n >= 0 ? n : undefined;
	}

	async function loadRecordings() {
		if (authState.user?.role !== 'admin') return;
		recLoading = true;
		recError = null;
		try {
			const res = await listAdminRecordings({
				limit: LIMIT,
				offset: recOffset,
				status,
				sort,
				min_likes: parseOptionalNonNegInt(minLikes),
				min_dislikes: parseOptionalNonNegInt(minDislikes),
				min_reports: parseOptionalNonNegInt(minReports)
			});
			recordings = res.items;
			recTotal = res.total;
		} catch (err) {
			recError = err instanceof Error ? err.message : 'Failed to load recordings';
		} finally {
			recLoading = false;
		}
	}

	async function loadReports() {
		if (authState.user?.role !== 'admin') return;
		repLoading = true;
		repError = null;
		try {
			const res = await listAdminReports({ limit: LIMIT, offset: repOffset });
			reports = res.items;
			repTotal = res.total;
		} catch (err) {
			repError = err instanceof Error ? err.message : 'Failed to load reports';
		} finally {
			repLoading = false;
		}
	}

	async function loadLiveFeedConfig() {
		if (authState.user?.role !== 'admin') return;
		liveLoading = true;
		liveError = null;
		try {
			const [books, current, timing] = await Promise.all([
				catalog.length > 0 ? Promise.resolve(catalog) : getBooks(),
				getAdminStreamRange(),
				getAdminStreamTiming()
			]);
			catalog = books;
			streamRange = current;
			draftMode = current.mode;
			streamTiming = timing;
			draftTimingMode = timing.mode;
			draftWpm = timing.wpm;
			draftFixedSeconds = timing.fixed_seconds;
			if (current.start) {
				startBook = current.start.book;
				startChapter = current.start.chapter;
			} else if (books.length > 0) {
				startBook = books[0].book;
				startChapter = 1;
			}
			if (current.end) {
				endBook = current.end.book;
				endChapter = current.end.chapter;
			} else if (books.length > 0) {
				const lastBook = books[books.length - 1];
				endBook = lastBook.book;
				endChapter = lastBook.chapters.length;
			}
		} catch (err) {
			liveError = err instanceof Error ? err.message : 'Failed to load live feed configuration';
		} finally {
			liveLoading = false;
		}
	}

	function handleStartBookChange() {
		startChapter = 1;
		liveSuccess = null;
	}

	function handleStartChapterChange() {
		liveSuccess = null;
	}

	function handleEndBookChange() {
		endChapter = 1;
		liveSuccess = null;
	}

	function handleEndChapterChange() {
		liveSuccess = null;
	}

	function useSingleStartChapter() {
		endBook = startBook;
		endChapter = startChapter;
		liveSuccess = null;
	}

	async function handleSaveLiveFeed(e: SubmitEvent) {
		e.preventDefault();
		if (draftRangeInvalid) return;
		liveSaving = true;
		liveError = null;
		liveSuccess = null;
		try {
			const updated = await updateAdminStreamRange(
				draftMode === 'full'
					? { mode: 'full' }
					: {
							mode: 'range',
							start: { book: startBook, chapter: startChapter },
							end: { book: endBook, chapter: endChapter }
						}
			);
			streamRange = updated;
			liveSuccess =
				updated.mode === 'full'
					? `Live feed updated to Full Bible (${updated.chapter_count.toLocaleString()} chapters, ${updated.verse_count.toLocaleString()} verses).`
					: `Live feed updated to ${updated.start?.book} ${updated.start?.chapter} – ${updated.end?.book} ${updated.end?.chapter} (${updated.chapter_count.toLocaleString()} ${updated.chapter_count === 1 ? 'chapter' : 'chapters'}, ${updated.verse_count.toLocaleString()} verses).`;
		} catch (err) {
			liveError = err instanceof Error ? err.message : 'Failed to update live feed';
		} finally {
			liveSaving = false;
		}
	}

	async function handleSaveTiming(e: SubmitEvent) {
		e.preventDefault();
		if (timingSaving) return;
		timingError = null;
		timingSuccess = null;

		const parsedWpm = Number(draftWpm);
		const parsedSeconds = Number(draftFixedSeconds);
		if (!Number.isInteger(parsedWpm) || parsedWpm < 1 || parsedWpm > 1000) {
			timingError = 'Words per minute must be a whole number between 1 and 1000.';
			return;
		}
		if (!Number.isInteger(parsedSeconds) || parsedSeconds < 1 || parsedSeconds > 300) {
			timingError = 'Fixed seconds must be a whole number between 1 and 300.';
			return;
		}

		timingSaving = true;
		try {
			const updated = await updateAdminStreamTiming({
				mode: draftTimingMode,
				fixed_seconds: parsedSeconds,
				wpm: parsedWpm
			});
			streamTiming = updated;
			draftTimingMode = updated.mode;
			draftWpm = updated.wpm;
			draftFixedSeconds = updated.fixed_seconds;
			timingSuccess =
				updated.mode === 'wpm'
					? `Verse pacing set to ${updated.wpm} words per minute (fixed fallback saved as ${updated.fixed_seconds}s).`
					: `Verse pacing set to ${updated.fixed_seconds} ${updated.fixed_seconds === 1 ? 'second' : 'seconds'} per verse (WPM saved as ${updated.wpm}).`;
		} catch (err) {
			timingError = err instanceof Error ? err.message : 'Failed to update verse pacing';
		} finally {
			timingSaving = false;
		}
	}

	$effect(() => {
		if (authState.user?.role !== 'admin') return;
		if (activeTab === 'recordings') {
			void status;
			void sort;
			void minLikes;
			void minDislikes;
			void minReports;
			void recOffset;
			void loadRecordings();
		} else if (activeTab === 'reports') {
			void repOffset;
			void loadReports();
		} else {
			void loadLiveFeedConfig();
		}
	});

	async function handleAccept(id: string) {
		actionBusyId = id;
		try {
			await acceptRecording(id);
			await loadRecordings();
		} finally {
			actionBusyId = null;
		}
	}

	async function handleRejectSubmit(e: SubmitEvent) {
		e.preventDefault();
		if (!rejectingId) return;
		actionBusyId = rejectingId;
		try {
			await rejectRecording(rejectingId, rejectReason.trim() || undefined);
			rejectingId = null;
			rejectReason = '';
			if (activeTab === 'recordings') {
				await loadRecordings();
			} else {
				await loadReports();
			}
		} finally {
			actionBusyId = null;
		}
	}

	async function handleDelete() {
		if (!deletingTarget) return;
		const id = deletingTarget.id;
		actionBusyId = id;
		try {
			await deleteRecording(id);
			deletingTarget = null;
			if (activeTab === 'recordings') {
				await loadRecordings();
			} else {
				await loadReports();
			}
		} finally {
			actionBusyId = null;
		}
	}

	async function handleDismissReports(id: string) {
		actionBusyId = id;
		try {
			await dismissRecordingReports(id);
			await loadReports();
		} finally {
			actionBusyId = null;
		}
	}
</script>

{#if authState.loading}
	<EmptyState variant="muted" message="Checking permissions..." />
{:else if authState.user?.role !== 'admin'}
	<Card elevated padding="lg" class="mx-auto max-w-md space-y-4 text-center">
		<h1 class="text-lg font-extrabold tracking-wide uppercase">Admin Access Required</h1>
		<p class="text-sm font-semibold text-base-content/75">
			You must be signed in as an administrator to review recordings and reports.
		</p>
		{#if !authState.user}
			<Button variant="primary" onclick={() => authState.openModal('login')}>Login</Button>
		{/if}
	</Card>
{:else}
	<div class="space-y-6">
		<PageHeader title="Admin Moderation">
			{#snippet actions()}
				<SegmentedNav
					items={[
						{ id: 'recordings', label: 'Pending' },
						{ id: 'reports', label: 'Reports' },
						{ id: 'live', label: 'Listen Settings' }
					]}
					activeId={activeTab}
					onSelect={(id) => (activeTab = id as 'recordings' | 'reports' | 'live')}
					ariaLabel="Moderation sections"
					class="w-full sm:w-auto"
				/>
			{/snippet}
		</PageHeader>

		{#if activeTab === 'recordings'}
			<Card elevated padding="sm" class="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
				<Field id="adm-status" label="Status">
					<select
						id="adm-status"
						bind:value={status}
						onchange={() => (recOffset = 0)}
						class="select w-full"
					>
						<option value="pending">Pending</option>
						<option value="accepted">Accepted</option>
						<option value="rejected">Rejected</option>
					</select>
				</Field>

				<Field id="adm-sort" label="Sort">
					<select
						id="adm-sort"
						bind:value={sort}
						onchange={() => (recOffset = 0)}
						class="select w-full"
					>
						<option value="newest">Newest</option>
						<option value="oldest">Oldest</option>
						<option value="likes_desc">Most Likes</option>
						<option value="dislikes_desc">Most Dislikes</option>
						<option value="reports_desc">Most Reports</option>
					</select>
				</Field>

				<Field id="adm-min-likes" label="Min Likes">
					<input
						id="adm-min-likes"
						type="number"
						min={0}
						bind:value={minLikes}
						oninput={() => (recOffset = 0)}
						placeholder="0"
						class="input w-full"
					/>
				</Field>

				<Field id="adm-min-dislikes" label="Min Dislikes">
					<input
						id="adm-min-dislikes"
						type="number"
						min={0}
						bind:value={minDislikes}
						oninput={() => (recOffset = 0)}
						placeholder="0"
						class="input w-full"
					/>
				</Field>

				<Field id="adm-min-reports" label="Min Reports">
					<input
						id="adm-min-reports"
						type="number"
						min={0}
						bind:value={minReports}
						oninput={() => (recOffset = 0)}
						placeholder="0"
						class="input w-full"
					/>
				</Field>
			</Card>

			{#if recLoading}
				<EmptyState variant="muted" message="Loading recordings..." />
			{:else if recError}
				<EmptyState variant="error" message={recError} />
			{:else if recordings.length === 0}
				<EmptyState message="No recordings match the current filters." />
			{:else}
				<div class="space-y-4">
					{#each recordings as item (item.id)}
						<Card elevated padding="md" class="space-y-3">
							<div class="flex flex-wrap items-center justify-between gap-2">
								<div class="flex flex-wrap items-center gap-2">
									<a
										href={resolve('/read/[book]/[chapter]', {
											book: item.book,
											chapter: String(item.chapter)
										})}
										class="btn border-base-300 bg-base-200 font-extrabold tracking-wider uppercase btn-xs hover:border-secondary hover:text-secondary"
									>
										{item.book}
										{item.chapter}:{item.verse}
									</a>
									<Badge
										variant={item.status === 'accepted'
											? 'brand'
											: item.status === 'rejected'
												? 'danger'
												: 'gold'}
									>
										{item.status}
									</Badge>
								</div>
								<div class="flex items-center gap-3 text-xs font-bold text-base-content/55">
									<a
										href={resolve('/users/[id]', { id: item.user_id })}
										class="link link-hover hover:text-info"
									>
										User {item.user_id.slice(0, 8)}
									</a>
									<span>{formatDateShort(item.created_at)}</span>
								</div>
							</div>

							<p class="ui-quote text-base leading-relaxed font-bold">“{item.text}”</p>

							<AudioPlayer src={item.audio_url} durationMs={item.duration_ms} compact />

							<div
								class="flex flex-wrap items-center justify-between gap-3 border-t border-base-300 pt-3"
							>
								<span class="text-xs font-bold text-base-content/60 tabular-nums">
									{item.likes} likes · {item.dislikes} dislikes · {item.reports} reports
								</span>

								<div class="flex flex-wrap items-center gap-2">
									{#if item.status !== 'accepted'}
										<Button
											variant="primary"
											size="sm"
											disabled={actionBusyId === item.id}
											onclick={() => handleAccept(item.id)}
											class="uppercase"
										>
											Accept
										</Button>
									{/if}
									{#if item.status !== 'rejected'}
										<Button
											variant="outline"
											size="sm"
											disabled={actionBusyId === item.id}
											onclick={() => {
												rejectingId = item.id;
												rejectReason = '';
											}}
											class="uppercase"
										>
											Reject
										</Button>
									{/if}
									<Button
										variant="danger"
										size="sm"
										disabled={actionBusyId === item.id}
										onclick={() =>
											(deletingTarget = {
												id: item.id,
												label: `${item.book} ${item.chapter}:${item.verse}`
											})}
										class="uppercase"
									>
										Delete
									</Button>
								</div>
							</div>
						</Card>
					{/each}
				</div>

				<Pagination
					total={recTotal}
					limit={LIMIT}
					offset={recOffset}
					onPageChange={(next: number) => (recOffset = next)}
				/>
			{/if}
		{:else if activeTab === 'reports'}
			{#if repLoading}
				<EmptyState variant="muted" message="Loading active reports..." />
			{:else if repError}
				<EmptyState variant="error" message={repError} />
			{:else if reports.length === 0}
				<EmptyState message="No active user reports." />
			{:else}
				<div class="space-y-4">
					{#each reports as rep (rep.recording_id)}
						<Card elevated padding="md" class="space-y-3">
							<div class="flex flex-wrap items-center justify-between gap-2">
								<a
									href={resolve('/read/[book]/[chapter]', {
										book: rep.book,
										chapter: String(rep.chapter)
									})}
									class="btn border-base-300 bg-base-200 font-extrabold tracking-wider uppercase btn-xs hover:border-secondary hover:text-secondary"
								>
									{rep.book}
									{rep.chapter}:{rep.verse}
								</a>
								<Badge variant="danger">{rep.reports.length} reports</Badge>
							</div>

							<p class="ui-quote text-base leading-relaxed font-bold">“{rep.text}”</p>

							<AudioPlayer src={rep.audio_url} compact />

							<div
								class="divide-y divide-base-300 overflow-hidden rounded-box border border-base-300 bg-base-200/60"
							>
								{#each rep.reports as detail, idx (idx)}
									<div
										class="flex flex-wrap items-baseline justify-between gap-2 px-3.5 py-2.5 text-xs"
									>
										<div class="min-w-0 flex-1">
											<span class="font-bold text-base-content/60">
												{detail.user_id.slice(0, 8)}
											</span>
											<span class="ml-2 font-semibold text-base-content">
												{detail.reason ?? '(No reason provided)'}
											</span>
										</div>
										<span class="shrink-0 font-bold text-base-content/55">
											{formatDateShort(detail.created_at)}
										</span>
									</div>
								{/each}
							</div>

							<div class="flex flex-wrap justify-end gap-2 border-t border-base-300 pt-3">
								<Button
									variant="primary"
									size="sm"
									disabled={actionBusyId === rep.recording_id}
									onclick={() => handleDismissReports(rep.recording_id)}
									class="uppercase"
								>
									Dismiss
								</Button>
								<Button
									variant="outline"
									size="sm"
									disabled={actionBusyId === rep.recording_id}
									onclick={() => {
										rejectingId = rep.recording_id;
										rejectReason = '';
									}}
									class="uppercase"
								>
									Reject
								</Button>
								<Button
									variant="danger"
									size="sm"
									disabled={actionBusyId === rep.recording_id}
									onclick={() =>
										(deletingTarget = {
											id: rep.recording_id,
											label: `${rep.book} ${rep.chapter}:${rep.verse}`
										})}
									class="uppercase"
								>
									Delete
								</Button>
							</div>
						</Card>
					{/each}
				</div>

				<Pagination
					total={repTotal}
					limit={LIMIT}
					offset={repOffset}
					onPageChange={(next: number) => (repOffset = next)}
				/>
			{/if}
		{:else if liveLoading && !streamRange}
			<EmptyState variant="muted" message="Loading live feed configuration..." />
		{:else if liveError && !streamRange}
			<EmptyState variant="error" message={liveError} />
		{:else}
			<div class="space-y-4">
				{#if streamRange}
					<Card elevated padding="md" class="flex flex-wrap items-center justify-between gap-3">
						<div class="space-y-1">
							<p class="text-xs font-extrabold tracking-wider text-base-content/60 uppercase">
								Currently Streaming
							</p>
							<p class="text-base font-extrabold text-base-content">
								{#if streamRange.mode === 'full'}
									Full Bible (Genesis 1 – Revelation 22)
								{:else if streamRange.start && streamRange.end}
									{#if streamRange.start.book === streamRange.end.book && streamRange.start.chapter === streamRange.end.chapter}
										{streamRange.start.book} {streamRange.start.chapter}
									{:else}
										{streamRange.start.book}
										{streamRange.start.chapter} – {streamRange.end.book}
										{streamRange.end.chapter}
									{/if}
								{/if}
							</p>
						</div>
						<Badge variant="fire">
							{streamRange.chapter_count.toLocaleString()}
							{streamRange.chapter_count === 1 ? 'chapter' : 'chapters'} · {streamRange.verse_count.toLocaleString()}
							{streamRange.verse_count === 1 ? 'verse' : 'verses'}
						</Badge>
					</Card>
				{/if}

				<Card elevated padding="none" class="divide-y divide-base-300 overflow-hidden">
					<div>
						<button
							type="button"
							aria-expanded={expandedLiveSection === 'mode'}
							onclick={() => (expandedLiveSection = expandedLiveSection === 'mode' ? null : 'mode')}
							class="flex w-full cursor-pointer items-center justify-between gap-2 px-5 py-4 text-left transition-colors hover:bg-base-200/60"
						>
							<span class="text-sm font-extrabold">Range</span>
							<span class="flex items-center gap-2">
								<span class="text-xs font-extrabold tracking-wider text-base-content/60 uppercase">
									{#if streamRange?.mode === 'range' && streamRange.start && streamRange.end}
										{streamRange.start.book}
										{streamRange.start.chapter} – {streamRange.end.book}
										{streamRange.end.chapter}
									{:else}
										Full Bible
									{/if}
								</span>
								<ChevronDown
									class="h-4 w-4 text-base-content/55 transition-transform duration-150 {expandedLiveSection ===
									'mode'
										? 'rotate-180'
										: ''}"
									strokeWidth={2.25}
									aria-hidden="true"
								/>
							</span>
						</button>

						{#if expandedLiveSection === 'mode'}
							<div class="border-t border-base-300 bg-base-200/50 p-5">
								<form onsubmit={handleSaveLiveFeed} class="space-y-5">
									<div class="space-y-2">
										<p class="text-xs font-extrabold tracking-wider text-base-content/60 uppercase">
											Stream Mode
										</p>
										<div class="flex flex-wrap gap-2">
											<Button
												type="button"
												variant={draftMode === 'full' ? 'primary' : 'outline'}
												size="sm"
												onclick={() => {
													draftMode = 'full';
													liveSuccess = null;
												}}
											>
												Full Bible
											</Button>
											<Button
												type="button"
												variant={draftMode === 'range' ? 'primary' : 'outline'}
												size="sm"
												onclick={() => {
													draftMode = 'range';
													liveSuccess = null;
												}}
											>
												Custom Chapter Range
											</Button>
										</div>
									</div>

									{#if draftMode === 'range'}
										<div class="space-y-4 rounded-box border border-base-300 bg-base-100 p-4">
											<div class="flex flex-wrap items-center justify-between gap-2">
												<p
													class="text-xs font-extrabold tracking-wider text-base-content/60 uppercase"
												>
													Start Chapter
												</p>
												<Button
													type="button"
													variant="outline"
													size="xs"
													onclick={useSingleStartChapter}
												>
													Single Chapter ({startBook}
													{startChapter})
												</Button>
											</div>
											<div class="grid gap-3 sm:grid-cols-2">
												<Field id="live-start-book" label="Book">
													<select
														id="live-start-book"
														bind:value={startBook}
														onchange={handleStartBookChange}
														class="select w-full"
													>
														{#each catalog as entry (entry.book)}
															<option value={entry.book}>{entry.book}</option>
														{/each}
													</select>
												</Field>
												<Field id="live-start-chapter" label="Chapter">
													<select
														id="live-start-chapter"
														bind:value={startChapter}
														onchange={handleStartChapterChange}
														class="select w-full"
													>
														{#each startChapterOptions as ch (ch)}
															<option value={ch}>{ch}</option>
														{/each}
													</select>
												</Field>
											</div>

											<div class="border-t border-base-300 pt-4">
												<p
													class="mb-3 text-xs font-extrabold tracking-wider text-base-content/60 uppercase"
												>
													End Chapter
												</p>
												<div class="grid gap-3 sm:grid-cols-2">
													<Field id="live-end-book" label="Book">
														<select
															id="live-end-book"
															bind:value={endBook}
															onchange={handleEndBookChange}
															class="select w-full"
														>
															{#each catalog as entry (entry.book)}
																<option value={entry.book}>{entry.book}</option>
															{/each}
														</select>
													</Field>
													<Field id="live-end-chapter" label="Chapter">
														<select
															id="live-end-chapter"
															bind:value={endChapter}
															onchange={handleEndChapterChange}
															class="select w-full"
														>
															{#each endChapterOptions as ch (ch)}
																<option value={ch}>{ch}</option>
															{/each}
														</select>
													</Field>
												</div>
											</div>
										</div>
									{/if}

									{#if draftRangeInvalid}
										<div class="alert alert-soft py-2.5 text-xs font-bold alert-error" role="alert">
											<span>Start chapter must not come after end chapter.</span>
										</div>
									{:else if draftCounts !== null}
										<p class="text-xs font-bold text-base-content/75 tabular-nums">
											Selection covers {draftCounts.chapters.toLocaleString()}
											{draftCounts.chapters === 1 ? 'chapter' : 'chapters'} ({draftCounts.verses.toLocaleString()}
											{draftCounts.verses === 1 ? 'verse' : 'verses'}).
										</p>
									{/if}

									{#if liveError}
										<div class="alert alert-soft py-2.5 text-xs font-bold alert-error" role="alert">
											<span>{liveError}</span>
										</div>
									{/if}
									{#if liveSuccess}
										<div class="alert alert-soft py-2.5 text-xs font-bold alert-success">
											<span>{liveSuccess}</span>
										</div>
									{/if}

									<div class="flex justify-end border-t border-base-300 pt-4">
										<Button
											type="submit"
											variant="primary"
											disabled={liveSaving || draftRangeInvalid}
										>
											{liveSaving ? 'Updating...' : 'Apply Live Feed'}
										</Button>
									</div>
								</form>
							</div>
						{/if}
					</div>

					<div>
						<button
							type="button"
							aria-expanded={expandedLiveSection === 'pacing'}
							onclick={() =>
								(expandedLiveSection = expandedLiveSection === 'pacing' ? null : 'pacing')}
							class="flex w-full cursor-pointer items-center justify-between gap-2 px-5 py-4 text-left transition-colors hover:bg-base-200/60"
						>
							<span class="text-sm font-extrabold">Pacing</span>
							<span class="flex items-center gap-2">
								<span
									class="text-xs font-extrabold tracking-wider text-base-content/60 uppercase tabular-nums"
								>
									{#if streamTiming}
										{streamTiming.mode === 'wpm'
											? `${streamTiming.wpm} WPM`
											: `${streamTiming.fixed_seconds}s fixed`}
									{:else}
										120 WPM
									{/if}
								</span>
								<ChevronDown
									class="h-4 w-4 text-base-content/55 transition-transform duration-150 {expandedLiveSection ===
									'pacing'
										? 'rotate-180'
										: ''}"
									strokeWidth={2.25}
									aria-hidden="true"
								/>
							</span>
						</button>

						{#if expandedLiveSection === 'pacing'}
							<div class="border-t border-base-300 bg-base-200/50 p-5">
								<form onsubmit={handleSaveTiming} class="space-y-5">
									<p class="text-xs font-semibold text-base-content/75">
										Controls how long verses without an accepted recording stay on screen in the
										Listen tab.
									</p>

									<div class="flex flex-wrap gap-2">
										<Button
											type="button"
											variant={draftTimingMode === 'wpm' ? 'primary' : 'outline'}
											size="sm"
											onclick={() => {
												draftTimingMode = 'wpm';
												timingSuccess = null;
											}}
										>
											Words Per Minute (WPM)
										</Button>
										<Button
											type="button"
											variant={draftTimingMode === 'fixed_seconds' ? 'primary' : 'outline'}
											size="sm"
											onclick={() => {
												draftTimingMode = 'fixed_seconds';
												timingSuccess = null;
											}}
										>
											Fixed Seconds
										</Button>
									</div>

									<div class="max-w-xs">
										{#if draftTimingMode === 'wpm'}
											<Field id="timing-wpm" label="Words Per Minute (WPM)">
												<input
													id="timing-wpm"
													type="number"
													min={1}
													max={1000}
													step={1}
													bind:value={draftWpm}
													oninput={() => (timingSuccess = null)}
													class="input w-full"
												/>
											</Field>
										{:else}
											<Field id="timing-fixed-seconds" label="Fixed Seconds (1s increments)">
												<input
													id="timing-fixed-seconds"
													type="number"
													min={1}
													max={300}
													step={1}
													bind:value={draftFixedSeconds}
													oninput={() => (timingSuccess = null)}
													class="input w-full"
												/>
											</Field>
										{/if}
									</div>

									{#if timingError}
										<div class="alert alert-soft py-2.5 text-xs font-bold alert-error" role="alert">
											<span>{timingError}</span>
										</div>
									{/if}
									{#if timingSuccess}
										<div class="alert alert-soft py-2.5 text-xs font-bold alert-success">
											<span>{timingSuccess}</span>
										</div>
									{/if}

									<div class="flex justify-end border-t border-base-300 pt-4">
										<Button type="submit" variant="primary" disabled={timingSaving}>
											{timingSaving ? 'Updating...' : 'Apply Pacing'}
										</Button>
									</div>
								</form>
							</div>
						{/if}
					</div>
				</Card>
			</div>
		{/if}
	</div>
{/if}

<Modal
	open={Boolean(deletingTarget)}
	onClose={() => (deletingTarget = null)}
	ariaLabel="Delete recording"
	title="Delete Recording?"
>
	<div class="space-y-4">
		<p class="text-sm font-semibold text-base-content/75">
			Permanently delete the recording for
			<span class="font-extrabold text-base-content">{deletingTarget?.label}</span>? This cannot be
			undone.
		</p>

		<div class="flex gap-3 pt-2">
			<Button
				variant="subtle"
				size="md"
				disabled={actionBusyId !== null}
				onclick={() => (deletingTarget = null)}
				class="flex-1 uppercase"
			>
				Cancel
			</Button>
			<Button
				variant="danger"
				size="md"
				disabled={actionBusyId !== null}
				onclick={() => void handleDelete()}
				class="flex-1 uppercase"
			>
				{actionBusyId !== null ? 'Deleting...' : 'Confirm Delete'}
			</Button>
		</div>
	</div>
</Modal>

<Modal
	open={Boolean(rejectingId)}
	onClose={() => (rejectingId = null)}
	ariaLabel="Reject recording"
	title="Reject Recording"
>
	<form onsubmit={handleRejectSubmit} class="space-y-4">
		<Field id="reject-reason" label="Rejection Reason (optional)">
			<textarea
				id="reject-reason"
				bind:value={rejectReason}
				maxlength={1000}
				rows={3}
				placeholder="Incorrect verse text, background noise, truncated audio..."
				class="textarea w-full"></textarea>
		</Field>

		<div class="flex gap-3 pt-1">
			<Button variant="subtle" size="md" onclick={() => (rejectingId = null)} class="flex-1">
				Cancel
			</Button>
			<Button
				type="submit"
				variant="danger"
				size="md"
				disabled={actionBusyId !== null}
				class="flex-1"
			>
				Confirm Reject
			</Button>
		</div>
	</form>
</Modal>
