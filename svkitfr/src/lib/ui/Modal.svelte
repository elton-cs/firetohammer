<script lang="ts">
	import type { Snippet } from 'svelte';
	import Button from './Button.svelte';

	interface Props {
		open: boolean;
		onClose: () => void;
		ariaLabel: string;
		title?: string;
		maxWidth?: 'sm' | 'md';
		showClose?: boolean;
		headerLeft?: Snippet;
		children: Snippet;
	}

	let {
		open,
		onClose,
		ariaLabel,
		title = undefined,
		maxWidth = 'md',
		showClose = true,
		headerLeft = undefined,
		children
	}: Props = $props();
</script>

{#if open}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
		role="dialog"
		aria-modal="true"
		aria-label={ariaLabel}
	>
		<div class="ui-card-modal w-full {maxWidth === 'sm' ? 'max-w-sm' : 'max-w-md'} p-6">
			<div
				class="mb-5 flex items-center justify-between gap-3 border-b border-[var(--border)] pb-3"
			>
				{#if headerLeft}
					{@render headerLeft()}
				{:else if title}
					<h2 class="text-sm font-bold tracking-wide uppercase">{title}</h2>
				{:else}
					<span></span>
				{/if}

				{#if showClose}
					<Button
						variant="subtle"
						size="xs"
						onclick={onClose}
						ariaLabel="Close dialog"
						class="h-7 w-7 !p-0"
					>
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
							<path d="M18 6 6 18" />
							<path d="m6 6 12 12" />
						</svg>
					</Button>
				{/if}
			</div>

			{@render children()}
		</div>
	</div>
{/if}
