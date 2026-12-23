<script lang="ts">
	import { fly } from 'svelte/transition';
	import { gamificationState, type ToastTone } from '#lib/state/gamification.svelte.ts';

	const toneClasses: Record<ToastTone, string> = {
		brand: 'alert-success',
		fire: 'bg-secondary text-secondary-content border-secondary',
		sky: 'alert-info',
		gold: 'alert-warning'
	};
</script>

{#if gamificationState.toasts.length > 0}
	<div
		class="pointer-events-none toast toast-end toast-top top-28 right-4 z-50 gap-2 sm:right-6 md:top-20"
		aria-live="polite"
	>
		{#each gamificationState.toasts as toast (toast.id)}
			<div
				transition:fly={{ x: 24, duration: 220 }}
				class="alert gap-2 py-2 text-xs font-extrabold tracking-wide uppercase shadow-md {toneClasses[
					toast.tone
				]}"
			>
				<span>{toast.label}</span>
				{#if toast.xp > 0}
					<span class="badge border-0 bg-black/15 badge-sm text-current tabular-nums">
						+{toast.xp} XP
					</span>
				{/if}
			</div>
		{/each}
	</div>
{/if}
