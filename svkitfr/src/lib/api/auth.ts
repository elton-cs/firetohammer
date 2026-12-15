import { apiFetch } from './client';
import type { AuthRequest, AuthResponse, RegisterRequest, UserProfileResponse } from './types';

export function register(body: RegisterRequest): Promise<AuthResponse> {
	return apiFetch<AuthResponse>('/api/auth/register', {
		method: 'POST',
		body: JSON.stringify(body)
	});
}

export function login(body: AuthRequest): Promise<AuthResponse> {
	return apiFetch<AuthResponse>('/api/auth/login', {
		method: 'POST',
		body: JSON.stringify(body)
	});
}

export function getMe(): Promise<UserProfileResponse> {
	return apiFetch<UserProfileResponse>('/api/auth/me');
}

export function logout(): Promise<void> {
	return apiFetch<void>('/api/auth/logout', {
		method: 'POST'
	});
}
