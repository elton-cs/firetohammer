<script lang="ts">
	interface Props {
		total: number;
		limit: number;
		offset: number;
		onPageChange: (newOffset: number) => void;
	}

	let { total, limit, offset, onPageChange }: Props = $props();

	const currentPage = $derived(Math.floor(offset / limit) + 1);
	const totalPages = $derived(Math.max(1, Math.ceil(total / limit)));
	const hasPrev = $derived(offset > 0);
	const hasNext = $derived(offset + limit < total);
</script>

{#if total > limit}
	<div class="flex items-center justify-between border-t border-[var(--border)] pt-4">
		<button
			type="button"
			disabled={!hasPrev}
			onclick={() => onPageChange(Math.max(0, offset - limit))}
			class="btn btn-subtle px-3 py-1 text-xs"
		>
			Previous
		</button>

		<span class="font-mono-meta text-xs text-[var(--ink-secondary)]">
			Page {currentPage} of {totalPages} · {total} total
		</span>

		<button
			type="button"
			disabled={!hasNext}
			onclick={() => onPageChange(offset + limit)}
			class="btn btn-subtle px-3 py-1 text-xs"
		>
			Next
		</button>
	</div>
{/if}
