import { PUB_WORKER_URL } from "$app/env/public";
import { Settings } from "#lib/sections/settings/index.svelte";
import { VertFile } from "#lib/types";
import { extractZip } from "#lib/util/file";
import { Converter, FormatInfo } from "../converter.svelte";
import { applyPriorities } from "../priority";

/**
 * "Server processing": conversions on the Chrysalis worker (the Rust service in /worker),
 * which runs LibreOffice, poppler and ffmpeg.
 *
 * The worker URL comes from PUB_WORKER_URL. The browser never sends the worker
 * token: the server in front of the worker adds it, so it stays off the client.
 */

const TEXT_DOCS = ["doc", "docx", "odt", "rtf", "txt", "html"];
const SHEETS = ["xls", "xlsx", "ods", "csv"];
const SLIDES = ["ppt", "pptx", "odp"];
export const WORKER_OFFICE_FORMATS = ["pdf", ...TEXT_DOCS, ...SHEETS, ...SLIDES];

const PICTURES = ["jpg", "jpeg", "png", "webp", "avif", "gif", "bmp", "tiff"];
const SOUNDS = ["mp3", "m4a", "aac", "ogg", "opus", "wav", "flac"];
const VIDEOS = ["mp4", "m4v", "mov", "mkv", "webm", "avi"];
const VIDEO_INPUTS = [
	...VIDEOS,
	...["wmv", "flv", "mpg", "mpeg", "ts", "mts", "m2ts", "3gp"],
];

// which outputs each kind of input can really produce (worker/src)
const ROUTES: { api: "office" | "transcode"; from: string[]; to: string[] }[] = [
	{ api: "office", from: TEXT_DOCS, to: ["pdf", ...TEXT_DOCS] },
	{ api: "office", from: SHEETS, to: ["pdf", "html", ...SHEETS] },
	{ api: "office", from: SLIDES, to: ["pdf", ...SLIDES] },
	{
		api: "office",
		from: ["pdf"],
		to: ["png", "jpg", ...TEXT_DOCS, ...SLIDES],
	},
	{ api: "transcode", from: PICTURES, to: PICTURES },
	{ api: "transcode", from: [...SOUNDS, "wma", "aiff"], to: SOUNDS },
	{ api: "transcode", from: VIDEO_INPUTS, to: [...VIDEOS, ...SOUNDS] },
];

const routeFor = (from: string, to: string) =>
	ROUTES.find(
		(r) => r.from.includes(from.slice(1)) && r.to.includes(to.slice(1)),
	);

export const workerCanConvert = (from: string, to: string): boolean =>
	!!routeFor(from, to);

// running requests per file, so cancelling stops the server too
const running = new Map<string, AbortController>();
export const stopServerJob = (file: VertFile) => running.get(file.id)?.abort();

async function post(
	owner: VertFile,
	path: string,
	fields: Record<string, string>,
	file: File,
): Promise<Response> {
	const form = new FormData();
	for (const [key, value] of Object.entries(fields)) form.append(key, value);
	form.append("file", file, file.name);

	const controller = new AbortController();
	running.set(owner.id, controller);
	try {
		const res = await fetch(`${PUB_WORKER_URL.replace(/\/$/, "")}/api/${path}`, {
			method: "POST",
			body: form,
			signal: controller.signal,
		});
		if (res.ok) {
			// read it here so cancelling also stops the download
			const blob = await res.blob();
			return new Response(blob, { headers: res.headers });
		}
		if ([502, 503, 504].includes(res.status))
			throw new Error("No conversion server is reachable right now.");
		throw new Error((await res.text()).slice(0, 300) || `Server error ${res.status}`);
	} finally {
		running.delete(owner.id);
	}
}

const rename = (name: string, ext: string) =>
	`${name.replace(/\.[^.]+$/, "")}${ext}`;

export class WorkerConverter extends Converter {
	public name = "worker";

	constructor() {
		super();
		const inputs = new Set(ROUTES.flatMap((r) => r.from));
		const outputs = new Set(ROUTES.flatMap((r) => r.to));
		this.supportedFormats = applyPriorities(
			this.name,
			[...new Set([...inputs, ...outputs])].map(
				(f) => new FormatInfo(f, inputs.has(f), outputs.has(f), true),
			),
		);
		this.status = "ready";
	}

	public async convert(input: VertFile, to: string): Promise<VertFile> {
		const route = routeFor(input.from, to);
		if (!route) throw new Error(`The server can't turn ${input.from} into ${to}.`);

		const { magickQuality, metadata } = Settings.instance.settings;
		const res = await post(
			input,
			route.api,
			{
				output: to.slice(1),
				quality: String(magickQuality || 90),
				metadata: metadata ? "1" : "0",
			},
			// the detected type wins over a wrong file extension
			new File([input.file], `input${input.from}`),
		);
		const blob = await res.blob();

		if (res.headers.get("Content-Type") !== "application/zip")
			return new VertFile(new File([blob], rename(input.name, to)), to);

		// several pages or sheets: keep them as separate files
		const parts = (await extractZip(new File([blob], "result.zip"))).map(
			({ filename, data }) =>
				new File(
					[new Uint8Array(data)],
					`${rename(input.name, "")}-${filename.replace(/^page-/, "")}`,
					{ type: to === ".png" ? "image/png" : to === ".jpg" ? "image/jpeg" : "" },
				),
		);
		const result = new VertFile(parts[0], to);
		result.parts = parts;
		return result;
	}
}

// formats the server can squeeze under a size (worker/src/fit.rs)
const FIT_MEDIA = [...VIDEOS, "mp3", "m4a", "aac", "ogg", "opus"];
export const FIT_IMAGES = PICTURES;
export const fitsMedia = (to: string) => FIT_MEDIA.includes(to.slice(1));
export const canFit = (to: string) =>
	!!PUB_WORKER_URL && (fitsMedia(to) || FIT_IMAGES.includes(to.slice(1)));

export async function fitToSize(
	owner: VertFile,
	source: File,
	to: string,
	targetMb: number,
): Promise<VertFile> {
	const res = await post(
		owner,
		"fit",
		{ output: to.slice(1), target_mb: String(targetMb) },
		source,
	);
	return new VertFile(new File([await res.blob()], rename(owner.name, to)), to);
}
