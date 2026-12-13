<script lang="ts">
	import { authState } from '#lib/state/auth.svelte.ts';
	import { Button, Field, Modal, SegmentedNav } from '#lib/ui/index.ts';

	let username = $state('');
	let password = $state('');
	let busy = $state(false);
	let errorMsg = $state<string | null>(null);

	$effect(() => {
		if (authState.modalOpen) {
			errorMsg = null;
		}
	});

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		if (busy) return;
		busy = true;
		errorMsg = null;
		try {
			if (authState.modalMode === 'login') {
				await authState.login({ username, password });
			} else {
				await authState.register({ username, password });
			}
			username = '';
			password = '';
		} catch (err) {
			errorMsg = err instanceof Error ? err.message : 'Authentication failed';
		} finally {
			busy = false;
		}
	}
</script>

<Modal
	open={authState.modalOpen}
	onClose={() => authState.closeModal()}
	ariaLabel="Authentication"
	maxWidth="sm"
>
	{#snippet headerLeft()}
		<SegmentedNav
			size="sm"
			items={[
				{ id: 'login', label: 'Sign In' },
				{ id: 'register', label: 'Register' }
			]}
			activeId={authState.modalMode}
			onSelect={(id) => (authState.modalMode = id as 'login' | 'register')}
			ariaLabel="Authentication mode"
		/>
	{/snippet}

	<form onsubmit={submit} class="space-y-4">
		<Field id="auth-username" label="Username">
			<input
				id="auth-username"
				type="text"
				bind:value={username}
				required
				maxlength={64}
				autocomplete="username"
				class="ui-input ui-input-pill"
			/>
		</Field>

		<Field id="auth-password" label="Password">
			<input
				id="auth-password"
				type="password"
				bind:value={password}
				required
				maxlength={256}
				autocomplete={authState.modalMode === 'login' ? 'current-password' : 'new-password'}
				class="ui-input ui-input-pill"
			/>
		</Field>

		{#if errorMsg}
			<p class="rounded-xl border border-[var(--border-ink)] px-3 py-2 text-xs">
				{errorMsg}
			</p>
		{/if}

		<Button type="submit" variant="primary" disabled={busy} class="w-full">
			{busy ? 'Please wait...' : authState.modalMode === 'login' ? 'Sign In' : 'Create Account'}
		</Button>
	</form>
</Modal>
