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
	<div class="flex items-center justify-between border-t border-[var(--border)] pt-5">
		<Button
			variant="subtle"
			size="sm"
			disabled={!hasPrev}
			onclick={() => onPageChange(Math.max(0, offset - limit))}
		>
			← Previous
		</Button>

		<span class="ui-label">
			Page {currentPage} of {totalPages} · {total} total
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
