import { defineEnvVars } from "@sveltejs/kit/env";

// every setting is optional, so a fresh clone builds without a .env file
const or = (fallback: string) => (value: string | undefined) =>
	value ?? fallback;

export const variables = defineEnvVars({
	PUB_ENV: {
		public: true,
		static: true,
		schema: or("production"),
		description:
			'Application environment: "production", "development", or "nightly".',
	},
	PUB_DISABLE_FAILURE_BLOCKS: {
		public: true,
		static: true,
		schema: or("true"),
		description:
			"Set to true to disable blocking video conversions of a file after repeated failures.",
	},
	PUB_WORKER_URL: {
		public: true,
		static: true,
		schema: or(""),
		description:
			"Base URL of the conversion worker (server processing). Leave empty to turn the worker off.",
	},
});
