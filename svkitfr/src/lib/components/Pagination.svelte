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
	<div class="flex flex-wrap items-center justify-between gap-2 border-t border-base-300 pt-5">
		<div class="join">
			<button
				type="button"
				class="btn join-item border-base-300 bg-base-100 font-bold btn-sm"
				disabled={!hasPrev}
				onclick={() => onPageChange(Math.max(0, offset - limit))}
			>
				← <span class="sm:hidden">Prev</span><span class="hidden sm:inline">Previous</span>
			</button>

			<span
				class="btn pointer-events-none join-item border-base-300 bg-base-200 text-xs font-bold text-base-content/70 tabular-nums btn-sm"
			>
				<span class="sm:hidden">{currentPage} / {totalPages}</span>
				<span class="hidden sm:inline">Page {currentPage} of {totalPages} · {total} total</span>
			</span>

			<button
				type="button"
				class="btn join-item border-base-300 bg-base-100 font-bold btn-sm"
				disabled={!hasNext}
				onclick={() => onPageChange(offset + limit)}
			>
				Next →
			</button>
		</div>
	</div>
{/if}
