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
	function handleKeydown(e: KeyboardEvent) {
		if (open && e.key === 'Escape') {
			e.preventDefault();
			onClose();
		}
	}

	function handleBackdropClick(e: MouseEvent) {
		if (e.target === e.currentTarget) {
			onClose();
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

{#if open}
	<!-- svelte-ignore a11y_click_events_have_key_events -->
	<div
		class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-[1px]"
		role="dialog"
		aria-modal="true"
		aria-label={ariaLabel}
		tabindex="-1"
		onclick={handleBackdropClick}
	>
		<div
			class="ui-card-modal max-h-[90dvh] w-full overflow-y-auto {maxWidth === 'sm'
				? 'max-w-sm'
				: 'max-w-md'} p-5 sm:p-6"
		>
			<div
				class="mb-5 flex items-center justify-between gap-3 border-b-2 border-[var(--border)] pb-3"
			>
				{#if headerLeft}
					{@render headerLeft()}
				{:else if title}
					<h2 class="text-sm font-extrabold tracking-wide uppercase sm:text-base">{title}</h2>
				{:else}
					<span></span>
				{/if}

				{#if showClose}
					<Button
						variant="subtle"
						size="xs"
						onclick={onClose}
						ariaLabel="Close dialog"
						class="h-9 !min-h-0 w-9 !p-0"
					>
						<svg
							class="h-4 w-4"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="2.5"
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
