<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		padding?: 'none' | 'sm' | 'md' | 'lg';
		class?: string;
		children: Snippet;
	}

	let { padding = 'md', class: className = '', children }: Props = $props();

	const padMap = {
		none: '',
		sm: 'p-4',
		md: 'p-5',
		lg: 'p-6 sm:p-8'
	};
</script>

<div class="ui-card {padMap[padding]} {className}">
	{@render children()}
</div>
