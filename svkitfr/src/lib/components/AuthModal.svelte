<script lang="ts">
	import type { Gender } from '#lib/api/index.ts';
	import { authState } from '#lib/state/auth.svelte.ts';
	import { Button, Field, Modal, SegmentedNav } from '#lib/ui/index.ts';
	import { COUNTRIES } from '#lib/utils/countries.ts';

	let username = $state('');
	let password = $state('');
	let name = $state('');
	let age = $state('');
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
		busy = true;
		errorMsg = null;
		try {
			if (authState.modalMode === 'login') {
				await authState.login({ username, password });
			} else {
				const ageStr = String(age ?? '').trim();
				const parsedAge = ageStr === '' ? null : Number(ageStr);
				if (
					parsedAge !== null &&
					(!Number.isInteger(parsedAge) || parsedAge < 0 || parsedAge > 150)
				) {
					errorMsg = 'Age must be a whole number between 0 and 150.';
					return;
				}
				await authState.register(
					{ username, password },
					{
						name: name.trim() === '' ? null : name.trim(),
						age: parsedAge,
						gender: gender === '' ? null : gender,
						country: country.trim() === '' ? null : country.trim()
					}
				);
			}
			username = '';
			password = '';
			name = '';
			age = '';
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
				class="ui-input"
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
				class="ui-input"
			/>
		</Field>

		{#if authState.modalMode === 'register'}
			<Field id="auth-name" label="Public Name">
				<input
					id="auth-name"
					type="text"
					bind:value={name}
					maxlength={100}
					autocomplete="name"
					class="ui-input"
				/>
			</Field>

			<div class="grid grid-cols-2 gap-3">
				<Field id="auth-age" label="Age">
					<input id="auth-age" type="number" min={0} max={150} bind:value={age} class="ui-input" />
				</Field>

				<Field id="auth-gender" label="Gender">
					<select id="auth-gender" bind:value={gender} class="ui-input">
						<option value="">-</option>
						<option value="male">Male</option>
						<option value="female">Female</option>
					</select>
				</Field>
			</div>

			<Field id="auth-country" label="Country">
				<select id="auth-country" bind:value={country} class="ui-input">
					<option value="">-</option>
					{#each COUNTRIES as item (item)}
						<option value={item}>{item}</option>
					{/each}
				</select>
			</Field>
		{/if}

		{#if errorMsg}
			<p class="rounded-lg border border-[var(--border-ink)] px-3 py-2 text-xs">
				{errorMsg}
			</p>
		{/if}

		<Button type="submit" variant="primary" disabled={busy} class="w-full">
			{busy ? 'Please wait...' : authState.modalMode === 'login' ? 'Login' : 'Create Account'}
		</Button>
	</form>
</Modal>
