import {
	getMe,
	login as apiLogin,
	logout as apiLogout,
	register as apiRegister,
	updateProfile as apiUpdateProfile,
	type AuthRequest,
	type UpdateProfileRequest,
	type UserProfileResponse
} from '#lib/api/index.ts';

class AuthState {
	user = $state<UserProfileResponse | null>(null);
	loading = $state(true);
	modalOpen = $state(false);
	modalMode = $state<'login' | 'register'>('login');

	async init() {
		this.loading = true;
		try {
			this.user = await getMe();
		} catch {
			this.user = null;
		} finally {
			this.loading = false;
		}
	}

	openModal(mode: 'login' | 'register' = 'login') {
		this.modalMode = mode;
		this.modalOpen = true;
	}

	closeModal() {
		this.modalOpen = false;
	}

	async login(req: AuthRequest) {
		await apiLogin(req);
		this.user = await getMe();
		this.modalOpen = false;
	}

	async register(req: AuthRequest, profile?: UpdateProfileRequest) {
		await apiRegister(req);
		const hasProfileFields =
			profile &&
			(profile.name != null ||
				profile.age != null ||
				profile.gender != null ||
				profile.country != null);
		if (hasProfileFields) {
			this.user = await apiUpdateProfile(profile);
		} else {
			this.user = await getMe();
		}
		this.modalOpen = false;
	}

	async logout() {
		await apiLogout();
		this.user = null;
	}

	async updateProfile(patch: UpdateProfileRequest) {
		this.user = await apiUpdateProfile(patch);
		return this.user;
	}
}

export const authState = new AuthState();
