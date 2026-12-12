<script lang="ts">
	import { page } from '$app/state';
	import { getPublicUser, type PublicUserProfile } from '#lib/api/index.ts';

	const userId = $derived(page.params.id ?? '');

	let profile = $state<PublicUserProfile | null>(null);
	let loading = $state(true);
	let errorMsg = $state<string | null>(null);

	$effect(() => {
		const id = userId;
		if (!id) return;
		loading = true;
		errorMsg = null;
		void getPublicUser(id)
			.then((res) => {
				profile = res;
			})
			.catch((err) => {
				errorMsg = err instanceof Error ? err.message : 'User not found';
				profile = null;
			})
			.finally(() => {
				loading = false;
			});
	});
</script>

<div class="mx-auto max-w-lg space-y-6">
	<h1 class="border-b border-[var(--border)] pb-3 text-xl font-semibold tracking-tight">
		Reader Profile
	</h1>

	{#if loading}
		<p class="text-sm text-[var(--ink-muted)]">Loading reader profile...</p>
	{:else if errorMsg}
		<p class="border border-[var(--border-strong)] p-4 text-sm">{errorMsg}</p>
	{:else if profile}
		<div class="card-bw divide-y divide-[var(--border)]">
			<div class="flex justify-between px-4 py-3 text-sm">
				<span class="text-[var(--ink-muted)]">Name</span>
				<span class="font-medium">{profile.name ?? 'Anonymous Reader'}</span>
			</div>
			<div class="flex justify-between px-4 py-3 text-sm">
				<span class="text-[var(--ink-muted)]">Country</span>
				<span>{profile.country ?? '—'}</span>
			</div>
			<div class="flex justify-between px-4 py-3 text-sm">
				<span class="text-[var(--ink-muted)]">Age</span>
				<span class="font-mono-meta">{profile.age ?? '—'}</span>
			</div>
			<div class="flex justify-between px-4 py-3 text-sm">
				<span class="text-[var(--ink-muted)]">Gender</span>
				<span class="capitalize">{profile.gender ?? '—'}</span>
			</div>
			<div class="flex justify-between px-4 py-3 text-xs">
				<span class="text-[var(--ink-muted)]">Reader ID</span>
				<span class="font-mono-meta text-[var(--ink-secondary)]">{profile.id}</span>
			</div>
		</div>
	{/if}
</div>
