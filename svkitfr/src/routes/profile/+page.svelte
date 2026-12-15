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
	<Card padding="lg" class="mx-auto max-w-md space-y-4 text-center">
		<h1 class="text-lg font-bold tracking-wide uppercase">Login Required</h1>
		<p class="text-xs text-[var(--ink-secondary)]">
			Log in or create an account to manage your profile, view stats, and track your recordings.
		</p>
		<Button variant="primary" onclick={() => authState.openModal('login')}>Login / Register</Button>
	</Card>
{:else}
	<div class="space-y-8">
		<header
			class="flex flex-wrap items-center justify-between gap-4 border-b-2 border-[var(--border)] pb-6"
		>
			<div class="flex items-center gap-3">
				<div
					class="flex h-12 w-12 items-center justify-center rounded-2xl border-2 border-[var(--sky-lip)] bg-[var(--sky)] text-lg font-extrabold text-white"
					aria-hidden="true"
				>
					{authState.user.username[0].toUpperCase()}
				</div>
				<div>
					<div class="flex items-center gap-2">
						<h1 class="text-xl font-extrabold tracking-wide uppercase">
							@{authState.user.username}
						</h1>
						{#if authState.user?.role === 'admin'}
							<Badge variant="solid" class="!border-purple-600 !bg-purple-600 !text-white">
								ADMIN
							</Badge>
						{/if}
					</div>
					<p class="text-xs font-bold text-[var(--ink-muted)]">
						🔥 {gamificationState.streak} day streak • ⚡ {gamificationState.xp.toLocaleString()} Total
						XP
					</p>
				</div>
			</div>

			<Button
				variant="subtle"
				size="md"
				onclick={() => authState.logout()}
				class="h-[38px] rounded-xl !px-4 !py-0 text-xs uppercase sm:h-[42px] sm:text-sm"
			>
				LOGOUT
				<svg
					class="h-4 w-4"
					viewBox="0 0 24 24"
					fill="none"
					stroke="currentColor"
					stroke-width="2"
					stroke-linecap="round"
					stroke-linejoin="round"
					aria-hidden="true"
				>
					<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
					<polyline points="16 17 21 12 16 7" />
					<line x1="21" y1="12" x2="9" y2="12" />
				</svg>
			</Button>
		</header>

		<!-- Daily Goal & Activity Stats -->
		<section class="grid grid-cols-1 gap-4 md:grid-cols-3">
			<Card elevated padding="md" class="space-y-3 bg-[var(--surface)]">
				<div class="flex items-center justify-between">
					<span class="ui-label">Daily Goal</span>
					<Badge variant={gamificationState.goalComplete ? 'brand' : 'gold'}>
						{gamificationState.goalComplete ? '🏆 Complete' : '⚡ In Progress'}
					</Badge>
				</div>
				<div class="text-2xl font-extrabold tabular-nums">
					{gamificationState.dailyXp}
					<span class="text-sm font-bold text-[var(--ink-muted)]">
						/ {gamificationState.dailyGoal} XP
					</span>
				</div>
				<div class="ui-progress-track !h-3">
					<div
						class="ui-progress-fill {gamificationState.goalComplete
							? '!bg-[var(--brand)]'
							: '!bg-[var(--gold)]'}"
						style:width="{gamificationState.dailyPct}%"
					></div>
				</div>
			</Card>

			{#if stats}
				<Card elevated padding="md" class="grid grid-cols-2 gap-4 sm:grid-cols-4 md:col-span-2">
					<StatMetric size="lg" accent="fire" value={stats.total_recordings} label="Total Fires" />
					<StatMetric
						size="lg"
						accent="brand"
						value={stats.unique_recordings}
						label="Unique Fires"
					/>
					<StatMetric size="lg" accent="sky" value={stats.total_listens} label="Total Listens" />
					<StatMetric size="lg" accent="gold" value={stats.unique_listens} label="Unique Listens" />
				</Card>
			{/if}
		</section>

		{#if stats}
			<section class="space-y-4 border-b-2 border-[var(--border)] pb-6">
				<div class="space-y-1.5">
					<div class="flex items-center justify-between text-xs font-bold">
						<span class="ui-label">🔥 Fires Coverage</span>
						<span class="text-[var(--ink-secondary)]">
							{stats.unique_recordings.toLocaleString()} / {stats.total_verses.toLocaleString()} verses
							({formatPct(firePct)})
						</span>
					</div>
					<div
						class="ui-progress-track !h-3.5 !rounded-full"
						role="progressbar"
						aria-label="Fires"
						aria-valuemin={0}
						aria-valuemax={100}
						aria-valuenow={Math.round(firePct)}
					>
						<div class="ui-progress-fill !bg-[var(--fire)]" style:width="{firePct}%"></div>
					</div>
				</div>

				<div class="space-y-1.5">
					<div class="flex items-center justify-between text-xs font-bold">
						<span class="ui-label">🎧 Listens Coverage</span>
						<span class="text-[var(--ink-secondary)]">
							{stats.unique_listens.toLocaleString()} / {stats.total_verses.toLocaleString()} verses ({formatPct(
								listenPct
							)})
						</span>
					</div>
					<div
						class="ui-progress-track !h-3.5 !rounded-full"
						role="progressbar"
						aria-label="Listens"
						aria-valuemin={0}
						aria-valuemax={100}
						aria-valuenow={Math.round(listenPct)}
					>
						<div class="ui-progress-fill !bg-[var(--sky)]" style:width="{listenPct}%"></div>
					</div>
				</div>
			</section>
		{/if}

		<section class="space-y-8">
			<form onsubmit={saveProfile} class="space-y-3 border-b border-[var(--border)] pb-8">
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
								class="ui-input"
							/>
						</Field>
					</div>

					<Field id="prof-gender" label="Gender">
						<select id="prof-gender" bind:value={gender} class="ui-input">
							<option value="">Unset</option>
							<option value="male">Male</option>
							<option value="female">Female</option>
						</select>
					</Field>

					<div class="col-span-1">
						<Field id="prof-country" label="Country">
							<select id="prof-country" bind:value={country} class="ui-input">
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
						class="col-span-2 h-[38px] rounded-xl !px-5 !py-0 text-xs uppercase sm:col-span-1 md:col-span-1"
					>
						{saving ? 'Saving...' : 'Save'}
					</Button>
				</div>

				{#if saveErr}
					<p class="rounded-lg border border-[var(--border-ink)] px-2.5 py-1.5 text-xs">
						{saveErr}
					</p>
				{:else if saveMsg}
					<p
						class="rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs"
					>
						{saveMsg}
					</p>
				{/if}
			</form>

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
											href={resolve('/read/[book]/[chapter]', {
												book: rec.book,
												chapter: String(rec.chapter)
											})}
											class="ui-label font-bold text-[var(--ink)] hover:underline"
										>
											{rec.book}
											{rec.chapter}:{rec.verse}
										</a>
										<Badge
											variant={rec.status === 'pending' ? 'outline' : 'solid'}
											class={rec.status === 'accepted'
												? '!border-green-600 !bg-green-600 !text-white'
												: rec.status === 'rejected'
													? '!border-[var(--accent-rec)] !bg-[var(--accent-rec)] !text-white'
													: ''}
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
									<p class="rounded-lg border border-[var(--border-ink)] p-2.5 text-xs">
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
