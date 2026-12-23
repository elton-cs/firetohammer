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
			<div class="flex items-center gap-4 border-b border-base-300 bg-base-200/60 p-5">
				<div class="avatar avatar-placeholder shrink-0" aria-hidden="true">
					<div
						class="h-14 w-14 rounded-box bg-info text-xl font-extrabold text-info-content shadow-xs"
					>
						<span>{(profile.name?.trim()?.[0] ?? 'R').toUpperCase()}</span>
					</div>
				</div>
				<div class="min-w-0">
					<h2 class="truncate text-lg font-extrabold text-base-content">
						{profile.name ?? 'Anonymous Reader'}
					</h2>
				</div>
			</div>

			<div class="divide-y divide-base-300">
				<div class="flex items-center justify-between gap-4 px-5 py-3.5 text-sm">
					<span
						class="shrink-0 text-xs font-extrabold tracking-wider text-base-content/60 uppercase"
					>
						Country
					</span>
					<span class="font-bold">{profile.country ?? '—'}</span>
				</div>
				<div class="flex items-center justify-between gap-4 px-5 py-3.5 text-sm">
					<span
						class="shrink-0 text-xs font-extrabold tracking-wider text-base-content/60 uppercase"
					>
						Gender
					</span>
					<span class="font-bold capitalize">{profile.gender ?? '—'}</span>
				</div>
				<div class="flex items-center justify-between gap-4 px-5 py-3.5 text-xs">
					<span
						class="shrink-0 text-xs font-extrabold tracking-wider text-base-content/60 uppercase"
					>
						Reader ID
					</span>
					<span class="min-w-0 text-right font-bold break-all text-base-content/75">
						{profile.id}
					</span>
				</div>
			</div>
		</Card>
	{/if}
</div>
