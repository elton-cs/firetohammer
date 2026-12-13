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
	<EmptyState variant="muted" message="Checking permissions..." />
{:else if authState.user?.role !== 'admin'}
	<Card padding="lg" class="mx-auto max-w-md space-y-3 text-center">
		<h1 class="text-lg font-bold tracking-wide uppercase">Admin Access Required</h1>
		<p class="text-xs text-[var(--ink-secondary)]">
			You must be signed in as an administrator to review recordings and reports.
		</p>
		{#if !authState.user}
			<Button variant="primary" onclick={() => authState.openModal('login')}>Sign In</Button>
		{/if}
	</Card>
{:else}
	<div class="space-y-6">
		<PageHeader
			title="Admin Moderation"
			subtitle="Review submitted recordings against NLT text and resolve user reports."
		>
			{#snippet actions()}
				<SegmentedNav
					size="sm"
					items={[
						{ id: 'recordings', label: 'Recordings Queue' },
						{ id: 'reports', label: 'Active Reports' }
					]}
					activeId={activeTab}
					onSelect={(id) => (activeTab = id as 'recordings' | 'reports')}
					ariaLabel="Moderation sections"
				/>
			{/snippet}
		</PageHeader>

		{#if activeTab === 'recordings'}
			<Card padding="sm" class="grid gap-3 bg-[var(--surface)] sm:grid-cols-5">
				<Field id="adm-status" label="Status">
					<select
						id="adm-status"
						bind:value={status}
						onchange={() => (recOffset = 0)}
						class="ui-input ui-input-pill"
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
						class="ui-input ui-input-pill"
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
						class="ui-input ui-input-pill"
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
						class="ui-input ui-input-pill"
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
						class="ui-input ui-input-pill"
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
						<Card padding="md" class="space-y-3">
							<div class="flex flex-wrap items-center justify-between gap-2">
								<div class="flex items-center gap-2">
									<a
										href={resolve('/bible/[book]/[chapter]', {
											book: item.book,
											chapter: String(item.chapter)
										})}
										class="ui-label font-bold text-[var(--ink)] hover:underline"
									>
										{item.book}
										{item.chapter}:{item.verse}
									</a>
									<Badge variant={item.status === 'accepted' ? 'solid' : 'outline'}>
										{item.status}
									</Badge>
								</div>
								<div class="flex items-center gap-3 text-xs text-[var(--ink-muted)]">
									<a
										href={resolve('/users/[id]', { id: item.user_id })}
										class="underline-offset-2 hover:text-[var(--ink)] hover:underline"
									>
										User {item.user_id.slice(0, 8)}
									</a>
									<span>{formatDateShort(item.created_at)}</span>
								</div>
							</div>

							<p class="text-base leading-relaxed font-medium">“{item.text}”</p>

							<AudioPlayer src={item.audio_url} durationMs={item.duration_ms} compact />

							<div
								class="flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border)] pt-3"
							>
								<span class="text-xs text-[var(--ink-secondary)]">
									{item.likes} likes · {item.dislikes} dislikes · {item.reports} reports
								</span>

								<div class="flex flex-wrap items-center gap-2">
									{#if item.status !== 'accepted'}
										<Button
											variant="primary"
											size="xs"
											disabled={actionBusyId === item.id}
											onclick={() => handleAccept(item.id)}
										>
											Accept
										</Button>
									{/if}
									{#if item.status !== 'rejected'}
										<Button
											variant="outline"
											size="xs"
											disabled={actionBusyId === item.id}
											onclick={() => {
												rejectingId = item.id;
												rejectReason = '';
											}}
										>
											Reject
										</Button>
									{/if}
									<Button
										variant="subtle"
										size="xs"
										disabled={actionBusyId === item.id}
										onclick={() => handleDelete(item.id)}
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
		{:else if repLoading}
			<EmptyState variant="muted" message="Loading active reports..." />
		{:else if repError}
			<EmptyState variant="error" message={repError} />
		{:else if reports.length === 0}
			<EmptyState message="No active user reports." />
		{:else}
			<div class="space-y-4">
				{#each reports as rep (rep.recording_id)}
					<Card padding="md" class="space-y-3">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<a
								href={resolve('/bible/[book]/[chapter]', {
									book: rep.book,
									chapter: String(rep.chapter)
								})}
								class="ui-label font-bold text-[var(--ink)] hover:underline"
							>
								{rep.book}
								{rep.chapter}:{rep.verse}
							</a>
							<Badge variant="solid">{rep.reports.length} reports</Badge>
						</div>

						<p class="text-base leading-relaxed font-medium">“{rep.text}”</p>

						<AudioPlayer src={rep.audio_url} compact />

						<div
							class="divide-y divide-[var(--border)] overflow-hidden rounded-xl border border-[var(--border)] bg-[var(--surface)]"
						>
							{#each rep.reports as detail, idx (idx)}
								<div class="flex flex-wrap items-baseline justify-between gap-2 px-3 py-2 text-xs">
									<div>
										<span class="text-[var(--ink-muted)]">
											{detail.user_id.slice(0, 8)}
										</span>
										<span class="ml-2 text-[var(--ink)]">
											{detail.reason ?? '(No reason provided)'}
										</span>
									</div>
									<span class="text-[var(--ink-muted)]">
										{formatDateShort(detail.created_at)}
									</span>
								</div>
							{/each}
						</div>

						<div class="flex flex-wrap justify-end gap-2 border-t border-[var(--border)] pt-3">
							<Button
								variant="primary"
								size="xs"
								disabled={actionBusyId === rep.recording_id}
								onclick={() => handleDismissReports(rep.recording_id)}
							>
								Dismiss Reports
							</Button>
							<Button
								variant="outline"
								size="xs"
								disabled={actionBusyId === rep.recording_id}
								onclick={() => {
									rejectingId = rep.recording_id;
									rejectReason = '';
								}}
							>
								Reject Recording
							</Button>
							<Button
								variant="subtle"
								size="xs"
								disabled={actionBusyId === rep.recording_id}
								onclick={() => handleDelete(rep.recording_id)}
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
	</div>
{/if}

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
				class="ui-input"></textarea>
		</Field>

		<div class="flex justify-end gap-2">
			<Button variant="subtle" size="sm" onclick={() => (rejectingId = null)}>Cancel</Button>
			<Button type="submit" variant="primary" size="sm" disabled={actionBusyId !== null}>
				Confirm Reject
			</Button>
		</div>
	</form>
</Modal>
