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

	apply(styleOverride?: string) {
		if (typeof document === 'undefined') return;
		const style = styleOverride ?? document.documentElement.getAttribute('data-style') ?? 'blocky';
		document.documentElement.setAttribute('data-theme', `${style}-${this.dark ? 'dark' : 'light'}`);
	}
}

export const themeState = new ThemeState();
