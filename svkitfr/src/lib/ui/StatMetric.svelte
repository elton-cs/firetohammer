<script lang="ts">
	interface Props {
		value: string | number;
		label: string;
		size?: 'md' | 'lg';
	}

	let { value, label, size = 'md' }: Props = $props();
</script>

<div>
	<div class="font-bold {size === 'lg' ? 'text-2xl' : 'text-lg'}">{value}</div>
	<div class="ui-label mt-0.5">{label}</div>
</div>
