import { resolve } from "$app/paths";

/** Folder the site is served from (BASE_PATH at build time), without a trailing slash. */
export const base = resolve("/").replace(/\/$/, "");

/** A pathname as the app's routes see it, without that folder. */
export const appPath = (pathname: string) =>
	base && pathname.startsWith(base)
		? pathname.slice(base.length) || "/"
		: pathname;
