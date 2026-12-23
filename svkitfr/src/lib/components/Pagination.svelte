<script lang="ts">
	import { Button } from '#lib/ui/index.ts';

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
	<div
		class="flex flex-wrap items-center justify-between gap-2 border-t-2 border-[var(--border)] pt-5"
	>
		<Button
			variant="subtle"
			size="sm"
			disabled={!hasPrev}
			onclick={() => onPageChange(Math.max(0, offset - limit))}
		>
			← <span class="sm:hidden">Prev</span><span class="hidden sm:inline">Previous</span>
		</Button>

		<span class="ui-label tabular-nums">
			<span class="sm:hidden">{currentPage} / {totalPages}</span>
			<span class="hidden sm:inline">Page {currentPage} of {totalPages} · {total} total</span>
		</span>

		<Button
			variant="subtle"
			size="sm"
			disabled={!hasNext}
			onclick={() => onPageChange(offset + limit)}
		>
			Next →
		</Button>
	</div>
{/if}
