<script lang="ts">
	import { fly } from 'svelte/transition';
	import { gamificationState, type ToastTone } from '#lib/state/gamification.svelte.ts';

	const toneClasses: Record<ToastTone, string> = {
		brand: 'border-[var(--border)] bg-[var(--brand)] text-white',
		fire: 'border-[var(--border)] bg-[var(--fire)] text-white',
		sky: 'border-[var(--border)] bg-[var(--sky)] text-white',
		gold: 'border-[var(--border)] bg-[var(--gold)] text-[#3c3c3c]'
	};
</script>

{#if gamificationState.toasts.length > 0}
	<div
		class="pointer-events-none fixed top-28 right-4 z-50 flex flex-col items-end gap-2 sm:right-6 md:top-20"
		aria-live="polite"
	>
		{#each gamificationState.toasts as toast (toast.id)}
			<div
				transition:fly={{ x: 24, duration: 220 }}
				class="ui-toast flex items-center gap-2 rounded-[var(--radius-ui)] border px-4 py-2 text-xs font-extrabold tracking-wide uppercase shadow-md {toneClasses[
					toast.tone
				]}"
			>
				{#if toast.tone === 'fire'}
					<span aria-hidden="true">🔥</span>
				{:else if toast.tone === 'gold'}
					<span aria-hidden="true">🏆</span>
				{:else}
					<span aria-hidden="true">⚡</span>
				{/if}
				<span>{toast.label}</span>
				{#if toast.xp > 0}
					<span class="rounded-xl bg-black/15 px-2 py-0.5 tabular-nums">+{toast.xp} XP</span>
				{/if}
			</div>
		{/each}
	</div>
{/if}
