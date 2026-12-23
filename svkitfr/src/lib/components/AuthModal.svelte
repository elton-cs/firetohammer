<script lang="ts">
	import type { Gender } from '#lib/api/index.ts';
	import { authState } from '#lib/state/auth.svelte.ts';
	import { Button, Field, Modal, SegmentedNav } from '#lib/ui/index.ts';
	import { COUNTRIES } from '#lib/utils/countries.ts';

	let username = $state('');
	let password = $state('');
	let name = $state('');
	let gender = $state<Gender | ''>('');
	let country = $state('');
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
		errorMsg = null;
		if (authState.modalMode === 'login') {
			if (username.trim() === '' || password === '') {
				errorMsg = 'Username and password are required.';
				return;
			}
		} else {
			if (
				username.trim() === '' ||
				password === '' ||
				name.trim() === '' ||
				gender === '' ||
				country.trim() === ''
			) {
				errorMsg = 'Username, password, public name, gender, and country are all required.';
				return;
			}
		}
		busy = true;
		try {
			if (authState.modalMode === 'login') {
				await authState.login({ username: username.trim(), password });
			} else {
				await authState.register({
					username: username.trim(),
					password,
					name: name.trim(),
					gender: gender as Gender,
					country: country.trim()
				});
			}
			username = '';
			password = '';
			name = '';
			gender = '';
			country = '';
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
				{ id: 'login', label: 'Login' },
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
				class="input w-full"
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
				class="input w-full"
			/>
		</Field>

		{#if authState.modalMode === 'register'}
			<Field id="auth-name" label="Public Name">
				<input
					id="auth-name"
					type="text"
					bind:value={name}
					required
					maxlength={100}
					autocomplete="name"
					class="input w-full"
				/>
			</Field>

			<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
				<Field id="auth-gender" label="Gender">
					<select id="auth-gender" bind:value={gender} required class="select w-full">
						<option value="">-</option>
						<option value="male">Male</option>
						<option value="female">Female</option>
					</select>
				</Field>

				<Field id="auth-country" label="Country">
					<select id="auth-country" bind:value={country} required class="select w-full">
						<option value="">-</option>
						{#each COUNTRIES as item (item)}
							<option value={item}>{item}</option>
						{/each}
					</select>
				</Field>
			</div>
		{/if}

		{#if errorMsg}
			<div class="alert alert-soft py-2.5 text-xs font-bold alert-error" role="alert">
				<span>{errorMsg}</span>
			</div>
		{/if}

		<Button type="submit" variant="primary" disabled={busy} class="w-full">
			{busy ? 'Please wait...' : authState.modalMode === 'login' ? 'Login' : 'Create Account'}
		</Button>
	</form>
</Modal>
