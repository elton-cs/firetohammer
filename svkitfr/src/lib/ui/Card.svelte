<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		padding?: 'none' | 'sm' | 'md' | 'lg';
		elevated?: boolean;
		class?: string;
		children: Snippet;
	}

	let { padding = 'md', elevated = false, class: className = '', children }: Props = $props();

	const padMap = {
		none: '',
		sm: 'p-4',
		md: 'p-5',
		lg: 'p-6 sm:p-8'
	};
</script>

<div
	class="card border-base-300 bg-base-100 card-border {elevated ? 'shadow-sm' : ''} {padMap[
		padding
	]} {className}"
>
	{@render children()}
</div>
