<script lang="ts">
	interface Props {
		value: string | number;
		label: string;
		size?: 'md' | 'lg';
		accent?: 'default' | 'brand' | 'fire' | 'sky' | 'gold';
	}

	let { value, label, size = 'md', accent = 'default' }: Props = $props();

	const accentMap = {
		default: 'text-[var(--ink)]',
		brand: 'text-[var(--brand)]',
		fire: 'text-[var(--fire)]',
		sky: 'text-[var(--sky)]',
		gold: 'text-[var(--gold-lip)] dark:text-[var(--gold)]'
	};
</script>

<div>
	<div
		class="font-extrabold tabular-nums {size === 'lg' ? 'text-2xl' : 'text-xl'} {accentMap[accent]}"
	>
		{value}
	</div>
	<div class="ui-label mt-0.5">{label}</div>
</div>
