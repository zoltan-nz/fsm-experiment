import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vitest/config';
import { playwright } from '@vitest/browser-playwright';
import { sveltekit } from '@sveltejs/kit/vite';

// Reuse the backend's mkcert certificate so the dev client and the backend WS
// endpoint share one locally-trusted CA (no per-origin trust prompts).
const cert = (file: string) => readFileSync(fileURLToPath(new URL(`../backend/certs/${file}`, import.meta.url)));

export default defineConfig({
	plugins: [tailwindcss(), sveltekit()],
	server: {
		// Serve over HTTPS directly. With `https` set, Vite's HMR socket upgrades
		// to wss on this same origin automatically — no proxy port pinning needed.
		https: {
			cert: cert('cert.pem'),
			key: cert('key.pem')
		}
	},
	test: {
		expect: { requireAssertions: true },
		projects: [
			{
				extends: './vite.config.ts',
				test: {
					name: 'client',
					browser: {
						enabled: true,
						provider: playwright(),
						instances: [{ browser: 'chromium', headless: true }]
					},
					include: ['src/**/*.svelte.{test,spec}.{js,ts}'],
					exclude: ['src/lib/server/**']
				}
			},

			{
				extends: './vite.config.ts',
				test: {
					name: 'server',
					environment: 'node',
					include: ['src/**/*.{test,spec}.{js,ts}'],
					exclude: ['src/**/*.svelte.{test,spec}.{js,ts}']
				}
			}
		]
	}
});
