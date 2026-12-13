<script lang="ts">
	import { page } from '$app/state';
	import { getPublicUser, type PublicUserProfile } from '#lib/api/index.ts';
	import { Card, EmptyState, PageHeader } from '#lib/ui/index.ts';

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
	<PageHeader title="Reader Profile" />

	{#if loading}
		<EmptyState variant="muted" message="Loading reader profile..." />
	{:else if errorMsg}
		<EmptyState variant="error" message={errorMsg} />
	{:else if profile}
		<Card padding="none" class="divide-y divide-[var(--border)] overflow-hidden">
			<div class="flex justify-between px-5 py-3.5 text-sm">
				<span class="ui-label">Name</span>
				<span class="font-bold">{profile.name ?? 'Anonymous Reader'}</span>
			</div>
			<div class="flex justify-between px-5 py-3.5 text-sm">
				<span class="ui-label">Country</span>
				<span>{profile.country ?? '—'}</span>
			</div>
			<div class="flex justify-between px-5 py-3.5 text-sm">
				<span class="ui-label">Age</span>
				<span>{profile.age ?? '—'}</span>
			</div>
			<div class="flex justify-between px-5 py-3.5 text-sm">
				<span class="ui-label">Gender</span>
				<span class="capitalize">{profile.gender ?? '—'}</span>
			</div>
			<div class="flex justify-between px-5 py-3.5 text-xs">
				<span class="ui-label">Reader ID</span>
				<span class="text-[var(--ink-secondary)]">{profile.id}</span>
			</div>
		</Card>
	{/if}
</div>
