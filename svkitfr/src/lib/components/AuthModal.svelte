<script lang="ts">
	import { authState } from '#lib/state/auth.svelte.ts';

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

{#if authState.modalOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
		role="dialog"
		aria-modal="true"
		aria-label="Authentication"
	>
		<div class="card-bw w-full max-w-sm p-6">
			<div class="mb-5 flex items-center justify-between border-b border-[var(--border)] pb-3">
				<div class="flex gap-4">
					<button
						type="button"
						onclick={() => (authState.modalMode = 'login')}
						class="cursor-pointer border-b-2 pb-1 text-xs font-semibold tracking-wide uppercase {authState.modalMode ===
						'login'
							? 'border-[var(--ink)] text-[var(--ink)]'
							: 'border-transparent text-[var(--ink-muted)]'}"
					>
						Sign In
					</button>
					<button
						type="button"
						onclick={() => (authState.modalMode = 'register')}
						class="cursor-pointer border-b-2 pb-1 text-xs font-semibold tracking-wide uppercase {authState.modalMode ===
						'register'
							? 'border-[var(--ink)] text-[var(--ink)]'
							: 'border-transparent text-[var(--ink-muted)]'}"
					>
						Register
					</button>
				</div>
				<button
					type="button"
					onclick={() => authState.closeModal()}
					class="btn btn-subtle px-2 py-1 text-xs"
				>
					Close
				</button>
			</div>

			<form onsubmit={submit} class="space-y-4">
				<div>
					<label
						for="auth-username"
						class="mb-1.5 block text-xs font-medium text-[var(--ink-secondary)]"
					>
						Username
					</label>
					<input
						id="auth-username"
						type="text"
						bind:value={username}
						required
						maxlength={64}
						autocomplete="username"
						class="input-bw"
					/>
				</div>

				<div>
					<label
						for="auth-password"
						class="mb-1.5 block text-xs font-medium text-[var(--ink-secondary)]"
					>
						Password
					</label>
					<input
						id="auth-password"
						type="password"
						bind:value={password}
						required
						maxlength={256}
						autocomplete={authState.modalMode === 'login' ? 'current-password' : 'new-password'}
						class="input-bw"
					/>
				</div>

				{#if errorMsg}
					<p class="border border-[var(--border-strong)] px-3 py-2 text-xs">
						{errorMsg}
					</p>
				{/if}

				<button type="submit" disabled={busy} class="btn btn-primary w-full">
					{busy ? 'Please wait...' : authState.modalMode === 'login' ? 'Sign In' : 'Create Account'}
				</button>
			</form>
		</div>
	</div>
{/if}
