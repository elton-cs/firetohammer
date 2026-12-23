<script lang="ts">
	import { LogOut } from '@lucide/svelte';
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
	import { gamificationState } from '#lib/state/gamification.svelte.ts';
	import {
		Badge,
		Button,
		Card,
		EmptyState,
		Field,
		SegmentedNav,
		StatMetric
	} from '#lib/ui/index.ts';
	import { COUNTRIES } from '#lib/utils/countries.ts';
	import { formatDateShort } from '#lib/utils/format.ts';

	const LIMIT = 20;

	let stats = $state<ProfileStatsResponse | null>(null);

	function calcPct(count: number, totalVerses: number): number {
		if (totalVerses <= 0) return 0;
		return Math.min(100, Math.max(0, (count / totalVerses) * 100));
	}

	function formatPct(pct: number): string {
		if (pct === 0) return '0%';
		if (pct < 0.01) return `${pct.toFixed(4)}%`;
		if (pct < 1) return `${pct.toFixed(2)}%`;
		return `${pct.toFixed(1)}%`;
	}

	const firePct = $derived(stats ? calcPct(stats.unique_recordings, stats.total_verses) : 0);
	const listenPct = $derived(stats ? calcPct(stats.unique_listens, stats.total_verses) : 0);

	// Profile form fields
	let name = $state('');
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

		try {
			await authState.updateProfile({
				name: name.trim() === '' ? null : name.trim(),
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
	<Card elevated padding="lg" class="mx-auto max-w-md space-y-4 text-center">
		<h1 class="text-lg font-extrabold tracking-wide uppercase">Login Required</h1>
		<p class="text-sm font-semibold text-base-content/75">
			Log in or create an account to manage your profile, view stats, and track your recordings.
		</p>
		<Button variant="primary" onclick={() => authState.openModal('login')}>Login / Register</Button>
	</Card>
{:else}
	<div class="space-y-8">
		<header class="flex flex-wrap items-center justify-between gap-4 border-b border-base-300 pb-6">
			<div class="flex min-w-0 items-center gap-3">
				<div class="avatar avatar-placeholder shrink-0" aria-hidden="true">
					<div
						class="h-12 w-12 rounded-box bg-info text-lg font-extrabold text-info-content shadow-xs"
					>
						<span>{authState.user.username[0].toUpperCase()}</span>
					</div>
				</div>
				<div class="min-w-0">
					<div class="flex flex-wrap items-center gap-2">
						<h1 class="truncate text-xl font-extrabold tracking-wide uppercase">
							@{authState.user.username}
						</h1>
						{#if authState.user?.role === 'admin'}
							<Badge variant="purple">ADMIN</Badge>
						{/if}
					</div>
					<p class="text-xs font-bold text-base-content/60 tabular-nums">
						{gamificationState.streak} day streak · {gamificationState.xp.toLocaleString()} XP
					</p>
				</div>
			</div>

			<Button variant="outline" size="md" onclick={() => authState.logout()} class="uppercase">
				Logout
				<LogOut class="h-4 w-4" strokeWidth={2.25} aria-hidden="true" />
			</Button>
		</header>

		<!-- Daily Goal & Activity Stats -->
		<section class="grid grid-cols-1 gap-4 md:grid-cols-3">
			<Card elevated padding="md" class="space-y-3">
				<div class="flex items-center justify-between">
					<span class="text-xs font-extrabold tracking-wider text-base-content/60 uppercase">
						Daily Goal
					</span>
					<Badge variant={gamificationState.goalComplete ? 'brand' : 'gold'}>
						{gamificationState.goalComplete ? 'Complete' : 'In Progress'}
					</Badge>
				</div>
				<div class="text-2xl font-extrabold tabular-nums">
					{gamificationState.dailyXp}
					<span class="text-sm font-bold text-base-content/55">
						/ {gamificationState.dailyGoal} XP
					</span>
				</div>
				<progress
					class="progress h-3 w-full {gamificationState.goalComplete
						? 'progress-success'
						: 'progress-warning'}"
					value={gamificationState.dailyPct}
					max="100"
				></progress>
			</Card>

			{#if stats}
				<div
					class="stats grid grid-cols-2 border border-base-300 bg-base-100 shadow-sm sm:grid-cols-4 md:col-span-2"
				>
					<StatMetric size="lg" accent="fire" value={stats.total_recordings} label="Total Fires" />
					<StatMetric
						size="lg"
						accent="brand"
						value={stats.unique_recordings}
						label="Unique Fires"
					/>
					<StatMetric size="lg" accent="sky" value={stats.total_listens} label="Total Listens" />
					<StatMetric size="lg" accent="gold" value={stats.unique_listens} label="Unique Listens" />
				</div>
			{/if}
		</section>

		{#if stats}
			<section class="space-y-4 border-b border-base-300 pb-6">
				<div class="space-y-1.5">
					<div class="flex flex-wrap items-center justify-between gap-1 text-xs font-bold">
						<span class="text-xs font-extrabold tracking-wider text-base-content/60 uppercase">
							Fires Coverage
						</span>
						<span class="text-base-content/75 tabular-nums">
							{stats.unique_recordings.toLocaleString()} / {stats.total_verses.toLocaleString()} verses
							({formatPct(firePct)})
						</span>
					</div>
					<progress
						class="progress h-3.5 w-full progress-secondary"
						value={firePct}
						max="100"
						aria-label="Fires"
					></progress>
				</div>

				<div class="space-y-1.5">
					<div class="flex flex-wrap items-center justify-between gap-1 text-xs font-bold">
						<span class="text-xs font-extrabold tracking-wider text-base-content/60 uppercase">
							Listens Coverage
						</span>
						<span class="text-base-content/75 tabular-nums">
							{stats.unique_listens.toLocaleString()} / {stats.total_verses.toLocaleString()} verses ({formatPct(
								listenPct
							)})
						</span>
					</div>
					<progress
						class="progress h-3.5 w-full progress-info"
						value={listenPct}
						max="100"
						aria-label="Listens"
					></progress>
				</div>
			</section>
		{/if}

		<section class="space-y-8">
			<form onsubmit={saveProfile} class="space-y-3 border-b border-base-300 pb-8">
				<div
					class="grid grid-cols-2 gap-3 sm:grid-cols-3 md:grid-cols-[1.5fr_1fr_1fr_auto] md:items-end"
				>
					<div class="col-span-2 sm:col-span-3 md:col-span-1">
						<Field id="prof-name" label="Public Name">
							<input
								id="prof-name"
								type="text"
								bind:value={name}
								maxlength={100}
								class="input w-full"
							/>
						</Field>
					</div>

					<Field id="prof-gender" label="Gender">
						<select id="prof-gender" bind:value={gender} class="select w-full">
							<option value="">Unset</option>
							<option value="male">Male</option>
							<option value="female">Female</option>
						</select>
					</Field>

					<div class="col-span-1">
						<Field id="prof-country" label="Country">
							<select id="prof-country" bind:value={country} class="select w-full">
								<option value="">Unset</option>
								{#if country && !COUNTRIES.includes(country)}
									<option value={country}>{country}</option>
								{/if}
								{#each COUNTRIES as item (item)}
									<option value={item}>{item}</option>
								{/each}
							</select>
						</Field>
					</div>

					<Button
						type="submit"
						variant="primary"
						size="md"
						disabled={saving}
						class="col-span-2 uppercase sm:col-span-1 md:col-span-1"
					>
						{saving ? 'Saving...' : 'Save'}
					</Button>
				</div>

				{#if saveErr}
					<div class="alert alert-soft py-2.5 text-xs font-bold alert-error" role="alert">
						<span>{saveErr}</span>
					</div>
				{:else if saveMsg}
					<div class="alert alert-soft py-2.5 text-xs font-bold alert-success">
						<span>{saveMsg}</span>
					</div>
				{/if}
			</form>

			<div class="space-y-4">
				<div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
					<h2 class="text-xs font-extrabold tracking-wider text-base-content uppercase">
						My Recordings
					</h2>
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
						class="w-full sm:w-auto"
					/>
				</div>

				{#if loadingRecs}
					<EmptyState variant="muted" message="Loading your recordings..." />
				{:else if recordings.length === 0}
					<EmptyState message="No recordings found for this filter." />
				{:else}
					<div class="space-y-4">
						{#each recordings as rec (rec.id)}
							<Card elevated padding="md" class="space-y-3">
								<div class="flex flex-wrap items-center justify-between gap-2">
									<div class="flex flex-wrap items-center gap-2">
										<a
											href={resolve('/read/[book]/[chapter]', {
												book: rec.book,
												chapter: String(rec.chapter)
											})}
											class="btn border-base-300 bg-base-200 font-extrabold tracking-wider uppercase btn-xs hover:border-secondary hover:text-secondary"
										>
											{rec.book}
											{rec.chapter}:{rec.verse}
										</a>
										<Badge
											variant={rec.status === 'accepted'
												? 'brand'
												: rec.status === 'rejected'
													? 'danger'
													: 'gold'}
										>
											{rec.status}
										</Badge>
									</div>
									<span class="text-xs font-bold text-base-content/55">
										{formatDateShort(rec.created_at)}
									</span>
								</div>

								<p class="ui-quote text-base leading-relaxed font-bold">
									“{rec.text}”
								</p>

								{#if rec.rejection_reason}
									<div class="alert alert-soft py-2 text-xs font-bold alert-error">
										<span>Rejection reason: {rec.rejection_reason}</span>
									</div>
								{/if}

								<AudioPlayer src={rec.audio_url} durationMs={rec.duration_ms} compact />

								<div
									class="flex flex-wrap items-center justify-between gap-3 border-t border-base-300 pt-3 text-xs"
								>
									<span class="font-bold text-base-content/60 tabular-nums">
										{rec.likes} likes · {rec.dislikes} dislikes
									</span>

									{#if confirmingDeleteId === rec.id}
										<div class="flex items-center gap-2">
											<Button variant="danger" size="xs" onclick={() => handleDelete(rec.id)}>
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
										<Button variant="ghost" size="xs" onclick={() => (confirmingDeleteId = rec.id)}>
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
