<script lang="ts">
	interface Props {
		value: string | number;
		label: string;
		size?: 'md' | 'lg';
		accent?: 'default' | 'brand' | 'fire' | 'sky' | 'gold';
	}

	let { value, label, size = 'md', accent = 'default' }: Props = $props();

	const accentMap = {
		default: 'text-base-content',
		brand: 'text-success',
		fire: 'text-secondary',
		sky: 'text-info',
		gold: 'text-warning'
	};
</script>

<div class="stat p-3 sm:p-4">
	<div
		class="stat-value font-extrabold tabular-nums {size === 'lg'
			? 'text-2xl'
			: 'text-xl'} {accentMap[accent]}"
	>
		{value}
	</div>
	<div class="stat-title mt-0.5 text-xs font-bold tracking-wider uppercase">{label}</div>
</div>
