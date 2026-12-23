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

<div class="mx-auto w-full max-w-lg space-y-6">
	<PageHeader title="Reader Profile" />

	{#if loading}
		<EmptyState variant="muted" message="Loading reader profile..." />
	{:else if errorMsg}
		<EmptyState variant="error" message={errorMsg} />
	{:else if profile}
		<Card elevated padding="none" class="overflow-hidden">
			<div class="flex items-center gap-4 border-b border-[var(--border)] bg-[var(--surface)] p-5">
				<div
					class="ui-avatar flex h-14 w-14 shrink-0 items-center justify-center rounded-[var(--radius-ui)] border border-[var(--border)] bg-[var(--sky)] text-xl font-extrabold text-white"
					aria-hidden="true"
				>
					{(profile.name?.trim()?.[0] ?? 'R').toUpperCase()}
				</div>
				<div class="min-w-0">
					<h2 class="truncate text-lg font-extrabold text-[var(--ink)]">
						{profile.name ?? 'Anonymous Reader'}
					</h2>
					<p class="text-xs font-bold text-[var(--ink-muted)]">
						{profile.country ?? 'Location unset'}
					</p>
				</div>
			</div>

			<div class="divide-y divide-[var(--border)]">
				<div class="flex items-center justify-between gap-4 px-5 py-3.5 text-sm">
					<span class="ui-label shrink-0">Country</span>
					<span class="font-bold">{profile.country ?? '—'}</span>
				</div>
				<div class="flex items-center justify-between gap-4 px-5 py-3.5 text-sm">
					<span class="ui-label shrink-0">Gender</span>
					<span class="font-bold capitalize">{profile.gender ?? '—'}</span>
				</div>
				<div class="flex items-center justify-between gap-4 px-5 py-3.5 text-xs">
					<span class="ui-label shrink-0">Reader ID</span>
					<span class="min-w-0 text-right font-bold break-all text-[var(--ink-secondary)]">
						{profile.id}
					</span>
				</div>
			</div>
		</Card>
	{/if}
</div>
