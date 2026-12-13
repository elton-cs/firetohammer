class ThemeState {
	dark = $state(false);

	init() {
		if (typeof window === 'undefined') return;
		const saved = localStorage.getItem('nlt_theme');
		this.dark =
			saved === 'dark' ||
			(!saved && (window.matchMedia?.('(prefers-color-scheme: dark)').matches ?? false));
		this.apply();
	}

	toggle() {
		this.dark = !this.dark;
		if (typeof window !== 'undefined') {
			localStorage.setItem('nlt_theme', this.dark ? 'dark' : 'light');
		}
		this.apply();
	}

	private apply() {
		if (typeof document === 'undefined') return;
		if (this.dark) {
			document.documentElement.setAttribute('data-theme', 'dark');
		} else {
			document.documentElement.removeAttribute('data-theme');
		}
	}
}

export const themeState = new ThemeState();
