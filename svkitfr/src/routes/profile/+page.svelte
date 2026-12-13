<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		deleteRecording,
		getProfileRecordings,
		getProfileStats,
		type Gender,
		type ProfileRecordingItem,
		type ProfileStatsResponse,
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
		PageHeader,
		SegmentedNav,
		StatMetric
	} from '#lib/ui/index.ts';
	import { formatDateShort } from '#lib/utils/format.ts';

	const LIMIT = 20;

	let stats = $state<ProfileStatsResponse | null>(null);

	// Profile form fields
	let name = $state('');
	let age = $state<string | number | null>('');
	let gender = $state<'' | Gender>('');
	let country = $state('');
	let saving = $state(false);
	let saveMsg = $state<string | null>(null);
	let saveErr = $state<string | null>(null);

	// Recordings list
	let statusFilter = $state<'all' | RecordingStatus>('all');
	let offset = $state(0);
	let recordings = $state<ProfileRecordingItem[]>([]);
	let total = $state(0);
	let loadingRecs = $state(false);
	let confirmingDeleteId = $state<string | null>(null);

	$effect(() => {
		const u = authState.user;
		if (!u) {
			stats = null;
			recordings = [];
			return;
		}
		name = u.name ?? '';
		age = u.age !== null ? String(u.age) : '';
		gender = u.gender ?? '';
		country = u.country ?? '';

		void getProfileStats()
			.then((res) => (stats = res))
			.catch(() => (stats = null));
	});

	async function loadRecordings() {
		if (!authState.user) return;
		loadingRecs = true;
		try {
			const res = await getProfileRecordings({
				limit: LIMIT,
				offset,
				status: statusFilter === 'all' ? undefined : statusFilter
			});
			recordings = res.items;
			total = res.total;
		} finally {
			loadingRecs = false;
		}
	}

	$effect(() => {
		if (!authState.user) return;
		void statusFilter;
		void offset;
		void loadRecordings();
	});

	async function saveProfile(e: SubmitEvent) {
		e.preventDefault();
		if (saving) return;
		saving = true;
		saveMsg = null;
		saveErr = null;

		const ageStr = String(age ?? '').trim();
		const parsedAge = ageStr === '' ? null : Number(ageStr);
		if (parsedAge !== null && (!Number.isInteger(parsedAge) || parsedAge < 0 || parsedAge > 150)) {
			saveErr = 'Age must be a whole number between 0 and 150.';
			saving = false;
			return;
		}

		try {
			await authState.updateProfile({
				name: name.trim() === '' ? null : name.trim(),
				age: parsedAge,
				gender: gender === '' ? null : gender,
				country: country.trim() === '' ? null : country.trim()
			});
			saveMsg = 'Profile updated.';
		} catch (err) {
			saveErr = err instanceof Error ? err.message : 'Update failed';
		} finally {
			saving = false;
		}
	}

	async function handleDelete(id: string) {
		try {
			await deleteRecording(id);
			confirmingDeleteId = null;
			await loadRecordings();
			stats = await getProfileStats().catch(() => stats);
		} catch {
			confirmingDeleteId = null;
		}
	}
</script>

{#if authState.loading}
	<EmptyState variant="muted" message="Loading session..." />
{:else if !authState.user}
	<Card padding="lg" class="mx-auto max-w-md space-y-4 text-center">
		<h1 class="text-lg font-bold tracking-wide uppercase">Sign In Required</h1>
		<p class="text-xs text-[var(--ink-secondary)]">
			Sign in or create an account to manage your profile, view stats, and track your recordings.
		</p>
		<Button variant="primary" onclick={() => authState.openModal('login')}>
			Sign In / Register
		</Button>
	</Card>
{:else}
	<div class="space-y-10">
		<PageHeader title={`@${authState.user.username}`}>
			{#snippet actions()}
				<Badge variant="outline">{authState.user?.role}</Badge>
				<Button variant="subtle" size="xs" onclick={() => authState.logout()}>Sign Out</Button>
			{/snippet}
		</PageHeader>

		{#if stats}
			<section class="grid grid-cols-3 gap-4 border-b border-[var(--border)] pb-8">
				<StatMetric size="lg" value={stats.total_recordings} label="Total Recordings" />
				<StatMetric size="lg" value={stats.total_listens} label="Total Listens" />
				<StatMetric size="lg" value={stats.unique_listens} label="Unique Verses Heard" />
			</section>
		{/if}

		<section class="grid gap-10 lg:grid-cols-[340px_1fr]">
			<Card padding="md" class="self-start">
				<form onsubmit={saveProfile} class="space-y-4">
					<h2 class="ui-label border-b border-[var(--border)] pb-2 font-bold text-[var(--ink)]">
						Public Reader Profile
					</h2>

					<Field id="prof-name" label="Name">
						<input
							id="prof-name"
							type="text"
							bind:value={name}
							maxlength={100}
							class="ui-input ui-input-pill"
						/>
					</Field>

					<div class="grid grid-cols-2 gap-3">
						<Field id="prof-age" label="Age">
							<input
								id="prof-age"
								type="number"
								min={0}
								max={150}
								bind:value={age}
								class="ui-input ui-input-pill"
							/>
						</Field>
						<Field id="prof-gender" label="Gender">
							<select id="prof-gender" bind:value={gender} class="ui-input ui-input-pill">
								<option value="">Unset</option>
								<option value="male">Male</option>
								<option value="female">Female</option>
							</select>
						</Field>
					</div>

					<Field id="prof-country" label="Country">
						<input
							id="prof-country"
							type="text"
							bind:value={country}
							maxlength={100}
							placeholder="US"
							class="ui-input ui-input-pill"
						/>
					</Field>

					{#if saveErr}
						<p class="rounded-xl border border-[var(--border-ink)] p-2.5 text-xs">{saveErr}</p>
					{/if}
					{#if saveMsg}
						<p class="rounded-xl border border-[var(--border)] bg-[var(--surface)] p-2.5 text-xs">
							{saveMsg}
						</p>
					{/if}

					<Button type="submit" variant="primary" size="sm" disabled={saving} class="w-full">
						{saving ? 'Saving...' : 'Save Profile'}
					</Button>
				</form>
			</Card>

			<div class="space-y-4">
				<div class="flex flex-wrap items-center justify-between gap-3">
					<h2 class="ui-label font-bold text-[var(--ink)]">My Recordings</h2>
					<SegmentedNav
						size="sm"
						items={[
							{ id: 'all', label: 'All' },
							{ id: 'pending', label: 'Pending' },
							{ id: 'accepted', label: 'Accepted' },
							{ id: 'rejected', label: 'Rejected' }
						]}
						activeId={statusFilter}
						onSelect={(id) => {
							statusFilter = id as 'all' | RecordingStatus;
							offset = 0;
						}}
						ariaLabel="Filter recordings by status"
					/>
				</div>

				{#if loadingRecs}
					<EmptyState variant="muted" message="Loading your recordings..." />
				{:else if recordings.length === 0}
					<EmptyState message="No recordings found for this filter." />
				{:else}
					<div class="space-y-3">
						{#each recordings as rec (rec.id)}
							<Card padding="sm" class="space-y-3">
								<div class="flex flex-wrap items-center justify-between gap-2">
									<div class="flex items-center gap-2">
										<a
											href={resolve('/bible/[book]/[chapter]', {
												book: rec.book,
												chapter: String(rec.chapter)
											})}
											class="ui-label font-bold text-[var(--ink)] hover:underline"
										>
											{rec.book}
											{rec.chapter}:{rec.verse}
										</a>
										<Badge
											variant={rec.status === 'accepted' ? 'solid' : 'outline'}
											class={rec.status === 'rejected' ? 'line-through' : ''}
										>
											{rec.status}
										</Badge>
									</div>
									<span class="text-xs text-[var(--ink-muted)]">
										{formatDateShort(rec.created_at)}
									</span>
								</div>

								<p class="text-sm leading-relaxed text-[var(--ink-secondary)]">
									“{rec.text}”
								</p>

								{#if rec.rejection_reason}
									<p class="rounded-xl border border-[var(--border-ink)] p-2.5 text-xs">
										Rejection reason: {rec.rejection_reason}
									</p>
								{/if}

								<AudioPlayer src={rec.audio_url} durationMs={rec.duration_ms} compact />

								<div
									class="flex items-center justify-between border-t border-[var(--border)] pt-2.5 text-xs"
								>
									<span class="text-[var(--ink-muted)]">
										{rec.likes} likes · {rec.dislikes} dislikes
									</span>

									{#if confirmingDeleteId === rec.id}
										<div class="flex items-center gap-2">
											<Button variant="primary" size="xs" onclick={() => handleDelete(rec.id)}>
												Confirm Delete
											</Button>
											<Button
												variant="subtle"
												size="xs"
												onclick={() => (confirmingDeleteId = null)}
											>
												Cancel
											</Button>
										</div>
									{:else}
										<Button
											variant="subtle"
											size="xs"
											onclick={() => (confirmingDeleteId = rec.id)}
										>
											Delete
										</Button>
									{/if}
								</div>
							</Card>
						{/each}
					</div>

					<Pagination
						{total}
						limit={LIMIT}
						{offset}
						onPageChange={(next: number) => (offset = next)}
					/>
				{/if}
			</div>
		</section>
	</div>
{/if}
