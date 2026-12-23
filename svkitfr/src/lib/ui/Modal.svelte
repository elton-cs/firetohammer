<script lang="ts">
	import type { Snippet } from 'svelte';
	import { X } from '@lucide/svelte';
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

	function handleKeydown(e: KeyboardEvent) {
		if (open && e.key === 'Escape') {
			e.preventDefault();
			onClose();
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

{#if open}
	<dialog open class="modal-open modal" aria-modal="true" aria-label={ariaLabel}>
		<div
			class="modal-box border border-base-300 bg-base-100 {maxWidth === 'sm'
				? 'max-w-sm'
				: 'max-w-md'}"
		>
			<div class="mb-5 flex items-center justify-between gap-3 border-b border-base-300 pb-3">
				{#if headerLeft}
					{@render headerLeft()}
				{:else if title}
					<h2 class="text-sm font-extrabold tracking-wide uppercase sm:text-base">{title}</h2>
				{:else}
					<span></span>
				{/if}

				{#if showClose}
					<Button variant="ghost" size="sm" circle onclick={onClose} ariaLabel="Close dialog">
						<X class="h-4 w-4" strokeWidth={2.5} aria-hidden="true" />
					</Button>
				{/if}
			</div>

			{@render children()}
		</div>

		<button
			type="button"
			class="modal-backdrop cursor-default"
			aria-label="Close dialog"
			onclick={onClose}
		></button>
	</dialog>
{/if}
