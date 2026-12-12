<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		acceptRecording,
		deleteRecording,
		dismissRecordingReports,
		listAdminRecordings,
		listAdminReports,
		rejectRecording,
		type AdminRecordingItem,
		type AdminRecordingSort,
		type AdminReportItem,
		type RecordingStatus
	} from '#lib/api/index.ts';
	import AudioPlayer from '#lib/components/AudioPlayer.svelte';
	import Pagination from '#lib/components/Pagination.svelte';
	import { authState } from '#lib/state/auth.svelte.ts';
	import { formatDateShort } from '#lib/utils/format.ts';

	const LIMIT = 20;

	let activeTab = $state<'recordings' | 'reports'>('recordings');

	// Recordings tab state
	let status = $state<RecordingStatus>('pending');
	let sort = $state<AdminRecordingSort>('newest');
	let minLikes = $state('');
	let minDislikes = $state('');
	let minReports = $state('');
	let recOffset = $state(0);
	let recordings = $state<AdminRecordingItem[]>([]);
	let recTotal = $state(0);
	let recLoading = $state(false);
	let recError = $state<string | null>(null);

	// Rejection reason inline modal/state
	let rejectingId = $state<string | null>(null);
	let rejectReason = $state('');
	let actionBusyId = $state<string | null>(null);

	// Reports tab state
	let repOffset = $state(0);
	let reports = $state<AdminReportItem[]>([]);
	let repTotal = $state(0);
	let repLoading = $state(false);
	let repError = $state<string | null>(null);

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
		} else {
			void repOffset;
			void loadReports();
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

	async function handleDelete(id: string) {
		actionBusyId = id;
		try {
			await deleteRecording(id);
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
	<p class="text-sm text-[var(--ink-muted)]">Checking permissions...</p>
{:else if authState.user?.role !== 'admin'}
	<div class="card-bw mx-auto max-w-md space-y-3 p-8 text-center">
		<h1 class="text-lg font-semibold">Admin Access Required</h1>
		<p class="text-xs text-[var(--ink-secondary)]">
			You must be signed in as an administrator to review recordings and reports.
		</p>
		{#if !authState.user}
			<button type="button" onclick={() => authState.openModal('login')} class="btn btn-primary">
				Sign In
			</button>
		{/if}
	</div>
{:else}
	<div class="space-y-6">
		<div
			class="flex flex-wrap items-end justify-between gap-4 border-b border-[var(--border)] pb-4"
		>
			<div>
				<h1 class="text-xl font-semibold tracking-tight">Admin Moderation</h1>
				<p class="mt-1 text-xs text-[var(--ink-secondary)]">
					Review submitted recordings against NLT text and resolve user reports.
				</p>
			</div>

			<div class="flex gap-1">
				<button
					type="button"
					onclick={() => (activeTab = 'recordings')}
					class="btn px-3 py-1.5 text-xs {activeTab === 'recordings'
						? 'btn-primary'
						: 'btn-subtle'}"
				>
					Recordings Queue
				</button>
				<button
					type="button"
					onclick={() => (activeTab = 'reports')}
					class="btn px-3 py-1.5 text-xs {activeTab === 'reports' ? 'btn-primary' : 'btn-subtle'}"
				>
					Active Reports
				</button>
			</div>
		</div>

		{#if activeTab === 'recordings'}
			<div class="grid gap-3 border border-[var(--border)] bg-[var(--surface)] p-4 sm:grid-cols-5">
				<div>
					<label for="adm-status" class="mb-1 block text-xs text-[var(--ink-secondary)]">
						Status
					</label>
					<select
						id="adm-status"
						bind:value={status}
						onchange={() => (recOffset = 0)}
						class="input-bw"
					>
						<option value="pending">Pending</option>
						<option value="accepted">Accepted</option>
						<option value="rejected">Rejected</option>
					</select>
				</div>

				<div>
					<label for="adm-sort" class="mb-1 block text-xs text-[var(--ink-secondary)]">Sort</label>
					<select id="adm-sort" bind:value={sort} onchange={() => (recOffset = 0)} class="input-bw">
						<option value="newest">Newest</option>
						<option value="oldest">Oldest</option>
						<option value="likes_desc">Most Likes</option>
						<option value="dislikes_desc">Most Dislikes</option>
						<option value="reports_desc">Most Reports</option>
					</select>
				</div>

				<div>
					<label for="adm-min-likes" class="mb-1 block text-xs text-[var(--ink-secondary)]">
						Min Likes
					</label>
					<input
						id="adm-min-likes"
						type="number"
						min={0}
						bind:value={minLikes}
						oninput={() => (recOffset = 0)}
						placeholder="0"
						class="input-bw"
					/>
				</div>

				<div>
					<label for="adm-min-dislikes" class="mb-1 block text-xs text-[var(--ink-secondary)]">
						Min Dislikes
					</label>
					<input
						id="adm-min-dislikes"
						type="number"
						min={0}
						bind:value={minDislikes}
						oninput={() => (recOffset = 0)}
						placeholder="0"
						class="input-bw"
					/>
				</div>

				<div>
					<label for="adm-min-reports" class="mb-1 block text-xs text-[var(--ink-secondary)]">
						Min Reports
					</label>
					<input
						id="adm-min-reports"
						type="number"
						min={0}
						bind:value={minReports}
						oninput={() => (recOffset = 0)}
						placeholder="0"
						class="input-bw"
					/>
				</div>
			</div>

			{#if recLoading}
				<p class="text-sm text-[var(--ink-muted)]">Loading recordings...</p>
			{:else if recError}
				<p class="border border-[var(--border-strong)] p-4 text-sm">{recError}</p>
			{:else if recordings.length === 0}
				<div class="card-bw p-8 text-center">
					<p class="text-xs text-[var(--ink-muted)]">No recordings match the current filters.</p>
				</div>
			{:else}
				<div class="space-y-4">
					{#each recordings as item (item.id)}
						<article class="card-bw space-y-3 p-5">
							<div class="flex flex-wrap items-center justify-between gap-2">
								<div class="flex items-center gap-2">
									<a
										href={resolve('/bible/[book]/[chapter]', {
											book: item.book,
											chapter: String(item.chapter)
										})}
										class="font-mono-meta text-xs font-semibold uppercase hover:underline"
									>
										{item.book}
										{item.chapter}:{item.verse}
									</a>
									<span class="badge-bw {item.status === 'accepted' ? 'badge-bw-solid' : ''}">
										{item.status}
									</span>
								</div>
								<div class="flex items-center gap-3 text-xs text-[var(--ink-muted)]">
									<a
										href={resolve('/users/[id]', { id: item.user_id })}
										class="underline-offset-2 hover:text-[var(--ink)] hover:underline"
									>
										User {item.user_id.slice(0, 8)}
									</a>
									<span class="font-mono-meta">{formatDateShort(item.created_at)}</span>
								</div>
							</div>

							<p class="font-serif-verse text-base leading-relaxed">“{item.text}”</p>

							<AudioPlayer src={item.audio_url} durationMs={item.duration_ms} compact />

							<div
								class="flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border)] pt-3"
							>
								<span class="font-mono-meta text-xs text-[var(--ink-secondary)]">
									{item.likes} likes · {item.dislikes} dislikes · {item.reports} reports
								</span>

								<div class="flex flex-wrap items-center gap-2">
									{#if item.status !== 'accepted'}
										<button
											type="button"
											disabled={actionBusyId === item.id}
											onclick={() => handleAccept(item.id)}
											class="btn btn-primary px-3 py-1 text-xs"
										>
											Accept
										</button>
									{/if}
									{#if item.status !== 'rejected'}
										<button
											type="button"
											disabled={actionBusyId === item.id}
											onclick={() => {
												rejectingId = item.id;
												rejectReason = '';
											}}
											class="btn px-3 py-1 text-xs"
										>
											Reject
										</button>
									{/if}
									<button
										type="button"
										disabled={actionBusyId === item.id}
										onclick={() => handleDelete(item.id)}
										class="btn btn-subtle px-3 py-1 text-xs"
									>
										Delete
									</button>
								</div>
							</div>
						</article>
					{/each}
				</div>

				<Pagination
					total={recTotal}
					limit={LIMIT}
					offset={recOffset}
					onPageChange={(next: number) => (recOffset = next)}
				/>
			{/if}
		{:else if repLoading}
			<p class="text-sm text-[var(--ink-muted)]">Loading active reports...</p>
		{:else if repError}
			<p class="border border-[var(--border-strong)] p-4 text-sm">{repError}</p>
		{:else if reports.length === 0}
			<div class="card-bw p-8 text-center">
				<p class="text-xs text-[var(--ink-muted)]">No active user reports.</p>
			</div>
		{:else}
			<div class="space-y-4">
				{#each reports as rep (rep.recording_id)}
					<article class="card-bw space-y-3 p-5">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<a
								href={resolve('/bible/[book]/[chapter]', {
									book: rep.book,
									chapter: String(rep.chapter)
								})}
								class="font-mono-meta text-xs font-semibold uppercase hover:underline"
							>
								{rep.book}
								{rep.chapter}:{rep.verse}
							</a>
							<span class="badge-bw badge-bw-solid">{rep.reports.length} reports</span>
						</div>

						<p class="font-serif-verse text-base leading-relaxed">“{rep.text}”</p>

						<AudioPlayer src={rep.audio_url} compact />

						<div
							class="divide-y divide-[var(--border)] border border-[var(--border)] bg-[var(--surface)]"
						>
							{#each rep.reports as detail, idx (idx)}
								<div class="flex flex-wrap items-baseline justify-between gap-2 px-3 py-2 text-xs">
									<div>
										<span class="font-mono-meta text-[var(--ink-muted)]">
											{detail.user_id.slice(0, 8)}
										</span>
										<span class="ml-2 text-[var(--ink)]">
											{detail.reason ?? '(No reason provided)'}
										</span>
									</div>
									<span class="font-mono-meta text-[var(--ink-muted)]">
										{formatDateShort(detail.created_at)}
									</span>
								</div>
							{/each}
						</div>

						<div class="flex flex-wrap justify-end gap-2 border-t border-[var(--border)] pt-3">
							<button
								type="button"
								disabled={actionBusyId === rep.recording_id}
								onclick={() => handleDismissReports(rep.recording_id)}
								class="btn btn-primary px-3 py-1 text-xs"
							>
								Dismiss Reports
							</button>
							<button
								type="button"
								disabled={actionBusyId === rep.recording_id}
								onclick={() => {
									rejectingId = rep.recording_id;
									rejectReason = '';
								}}
								class="btn px-3 py-1 text-xs"
							>
								Reject Recording
							</button>
							<button
								type="button"
								disabled={actionBusyId === rep.recording_id}
								onclick={() => handleDelete(rep.recording_id)}
								class="btn btn-subtle px-3 py-1 text-xs"
							>
								Delete
							</button>
						</div>
					</article>
				{/each}
			</div>

			<Pagination
				total={repTotal}
				limit={LIMIT}
				offset={repOffset}
				onPageChange={(next: number) => (repOffset = next)}
			/>
		{/if}
	</div>
{/if}

{#if rejectingId}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
		role="dialog"
		aria-modal="true"
		aria-label="Reject recording"
	>
		<div class="card-bw w-full max-w-md p-6">
			<div class="mb-4 flex items-center justify-between border-b border-[var(--border)] pb-3">
				<h2 class="text-sm font-semibold tracking-wide uppercase">Reject Recording</h2>
				<button
					type="button"
					onclick={() => (rejectingId = null)}
					class="btn btn-subtle px-2 py-1 text-xs"
				>
					Close
				</button>
			</div>

			<form onsubmit={handleRejectSubmit} class="space-y-4">
				<div>
					<label
						for="reject-reason"
						class="mb-1.5 block text-xs font-medium text-[var(--ink-secondary)]"
					>
						Rejection Reason (optional)
					</label>
					<textarea
						id="reject-reason"
						bind:value={rejectReason}
						maxlength={1000}
						rows={3}
						placeholder="Incorrect verse text, background noise, truncated audio..."
						class="input-bw"></textarea>
				</div>

				<div class="flex justify-end gap-2">
					<button type="button" onclick={() => (rejectingId = null)} class="btn btn-subtle">
						Cancel
					</button>
					<button type="submit" disabled={actionBusyId !== null} class="btn btn-primary">
						Confirm Reject
					</button>
				</div>
			</form>
		</div>
	</div>
{/if}
