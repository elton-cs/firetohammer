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
	<p class="text-sm text-[var(--ink-muted)]">Loading session...</p>
{:else if !authState.user}
	<div class="card-bw mx-auto max-w-md space-y-4 p-8 text-center">
		<h1 class="text-lg font-semibold">Sign In Required</h1>
		<p class="text-xs text-[var(--ink-secondary)]">
			Sign in or create an account to manage your profile, view stats, and track your recordings.
		</p>
		<button type="button" onclick={() => authState.openModal('login')} class="btn btn-primary">
			Sign In / Register
		</button>
	</div>
{:else}
	<div class="space-y-10">
		<div
			class="flex flex-wrap items-center justify-between gap-4 border-b border-[var(--border)] pb-4"
		>
			<div>
				<h1 class="text-xl font-semibold tracking-tight">@{authState.user.username}</h1>
				<span class="badge-bw mt-1">{authState.user.role}</span>
			</div>
			<button type="button" onclick={() => authState.logout()} class="btn btn-subtle text-xs">
				Sign Out
			</button>
		</div>

		{#if stats}
			<section class="grid grid-cols-3 gap-4 border-b border-[var(--border)] pb-8">
				<div>
					<div class="font-mono-meta text-2xl font-semibold">{stats.total_recordings}</div>
					<div class="text-xs text-[var(--ink-muted)]">Total Recordings</div>
				</div>
				<div>
					<div class="font-mono-meta text-2xl font-semibold">{stats.total_listens}</div>
					<div class="text-xs text-[var(--ink-muted)]">Total Listens</div>
				</div>
				<div>
					<div class="font-mono-meta text-2xl font-semibold">{stats.unique_listens}</div>
					<div class="text-xs text-[var(--ink-muted)]">Unique Verses Heard</div>
				</div>
			</section>
		{/if}

		<section class="grid gap-10 lg:grid-cols-[340px_1fr]">
			<form onsubmit={saveProfile} class="card-bw space-y-4 self-start p-5">
				<h2
					class="border-b border-[var(--border)] pb-2 text-xs font-semibold tracking-wide uppercase"
				>
					Public Reader Profile
				</h2>

				<div>
					<label for="prof-name" class="mb-1 block text-xs text-[var(--ink-secondary)]">Name</label>
					<input id="prof-name" type="text" bind:value={name} maxlength={100} class="input-bw" />
				</div>

				<div class="grid grid-cols-2 gap-3">
					<div>
						<label for="prof-age" class="mb-1 block text-xs text-[var(--ink-secondary)]">Age</label>
						<input
							id="prof-age"
							type="number"
							min={0}
							max={150}
							bind:value={age}
							class="input-bw"
						/>
					</div>
					<div>
						<label for="prof-gender" class="mb-1 block text-xs text-[var(--ink-secondary)]">
							Gender
						</label>
						<select id="prof-gender" bind:value={gender} class="input-bw">
							<option value="">Unset</option>
							<option value="male">Male</option>
							<option value="female">Female</option>
						</select>
					</div>
				</div>

				<div>
					<label for="prof-country" class="mb-1 block text-xs text-[var(--ink-secondary)]">
						Country
					</label>
					<input
						id="prof-country"
						type="text"
						bind:value={country}
						maxlength={100}
						placeholder="US"
						class="input-bw"
					/>
				</div>

				{#if saveErr}
					<p class="border border-[var(--border-strong)] p-2 text-xs">{saveErr}</p>
				{/if}
				{#if saveMsg}
					<p class="border border-[var(--border)] bg-[var(--surface)] p-2 text-xs">{saveMsg}</p>
				{/if}

				<button type="submit" disabled={saving} class="btn btn-primary w-full text-xs">
					{saving ? 'Saving...' : 'Save Profile'}
				</button>
			</form>

			<div class="space-y-4">
				<div class="flex flex-wrap items-center justify-between gap-3">
					<h2 class="text-xs font-semibold tracking-wide uppercase">My Recordings</h2>
					<div class="flex flex-wrap gap-1">
						{#each ['all', 'pending', 'accepted', 'rejected'] as st (st)}
							<button
								type="button"
								onclick={() => {
									statusFilter = st as 'all' | RecordingStatus;
									offset = 0;
								}}
								class="btn px-2.5 py-1 text-xs uppercase {statusFilter === st
									? 'btn-primary'
									: 'btn-subtle'}"
							>
								{st}
							</button>
						{/each}
					</div>
				</div>

				{#if loadingRecs}
					<p class="text-sm text-[var(--ink-muted)]">Loading your recordings...</p>
				{:else if recordings.length === 0}
					<div class="card-bw p-8 text-center">
						<p class="text-xs text-[var(--ink-muted)]">No recordings found for this filter.</p>
					</div>
				{:else}
					<div class="space-y-3">
						{#each recordings as rec (rec.id)}
							<article class="card-bw space-y-3 p-4">
								<div class="flex flex-wrap items-center justify-between gap-2">
									<div class="flex items-center gap-2">
										<a
											href={resolve('/bible/[book]/[chapter]', {
												book: rec.book,
												chapter: String(rec.chapter)
											})}
											class="font-mono-meta text-xs font-semibold uppercase hover:underline"
										>
											{rec.book}
											{rec.chapter}:{rec.verse}
										</a>
										<span
											class="badge-bw {rec.status === 'accepted'
												? 'badge-bw-solid'
												: rec.status === 'rejected'
													? 'line-through'
													: ''}"
										>
											{rec.status}
										</span>
									</div>
									<span class="font-mono-meta text-xs text-[var(--ink-muted)]">
										{formatDateShort(rec.created_at)}
									</span>
								</div>

								<p class="font-serif-verse text-sm leading-relaxed text-[var(--ink-secondary)]">
									“{rec.text}”
								</p>

								{#if rec.rejection_reason}
									<p class="border border-[var(--border-strong)] p-2 text-xs">
										Rejection reason: {rec.rejection_reason}
									</p>
								{/if}

								<AudioPlayer src={rec.audio_url} durationMs={rec.duration_ms} compact />

								<div
									class="flex items-center justify-between border-t border-[var(--border)] pt-2 text-xs"
								>
									<span class="font-mono-meta text-[var(--ink-muted)]">
										{rec.likes} likes · {rec.dislikes} dislikes
									</span>

									{#if confirmingDeleteId === rec.id}
										<div class="flex items-center gap-2">
											<button
												type="button"
												onclick={() => handleDelete(rec.id)}
												class="btn btn-primary px-2.5 py-1 text-xs"
											>
												Confirm Delete
											</button>
											<button
												type="button"
												onclick={() => (confirmingDeleteId = null)}
												class="btn btn-subtle px-2.5 py-1 text-xs"
											>
												Cancel
											</button>
										</div>
									{:else}
										<button
											type="button"
											onclick={() => (confirmingDeleteId = rec.id)}
											class="btn btn-subtle px-2.5 py-1 text-xs"
										>
											Delete
										</button>
									{/if}
								</div>
							</article>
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
