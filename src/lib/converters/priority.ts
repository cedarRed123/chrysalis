import type { FormatInfo } from "./converter.svelte";

export const DEFAULT_PRIORITY = 1;

export const PREFERRED_PRIORITY = 5;

const normalize = (format: string) =>
	(format.startsWith(".") ? format.slice(1) : format).toLowerCase();

export const FORMAT_ENGINES: Record<string, string[]> = {
	// office formats VERT's Pandoc build doesn't cover: the worker (LibreOffice) handles them
	xls: ["worker"],
	xlsx: ["worker"],
	ods: ["worker"],
	ppt: ["worker"],
	pptx: ["worker"],
	odp: ["worker"],
	pdf: ["worker"],

	// images - prefer libvips for speed & memory efficiency, then ImageMagick
	png: ["libvips", "imagemagick"],
	jpg: ["libvips", "imagemagick"],
	jpeg: ["libvips", "imagemagick"],
	jpe: ["libvips", "imagemagick"],
	jfif: ["libvips", "imagemagick"],
	tif: ["libvips", "imagemagick"],
	tiff: ["libvips", "imagemagick"],
	avif: ["libvips", "imagemagick"],
	jxl: ["libvips", "imagemagick"],
	svg: ["libvips", "imagemagick"],
	heic: ["libvips", "imagemagick"],
	heif: ["libvips", "imagemagick"],
	ppm: ["libvips", "imagemagick"],
	pnm: ["libvips", "imagemagick"],

	// formats that are both image and video (animated formats) — image engines first, then video
	webp: ["libvips", "imagemagick", "ffmpeg-video"],
	gif: ["libvips", "imagemagick", "ffmpeg-video"],
	apng: ["ffmpeg-video"],

	// video - local supported (ffmpeg-wasm is slow, even with multithreading, so it's last)
	mp4: ["mediabunny", "ffmpeg-video"],
	m4v: ["mediabunny", "ffmpeg-video"],
	mkv: ["mediabunny", "ffmpeg-video"],
	webm: ["mediabunny", "ffmpeg-video"],
	mov: ["mediabunny", "ffmpeg-video"],
	f4v: ["mediabunny", "ffmpeg-video"],
	"3gp": ["mediabunny", "ffmpeg-video"],
	"3g2": ["mediabunny", "ffmpeg-video"],
	mts: ["mediabunny", "ffmpeg-video"],
	m2ts: ["mediabunny", "ffmpeg-video"],
	ts: ["mediabunny", "ffmpeg-video"],

	// video
	avi: ["ffmpeg-video"],
	wmv: ["ffmpeg-video"],
	mpg: ["ffmpeg-video"],
	mpeg: ["ffmpeg-video"],
	flv: ["ffmpeg-video"],
	vob: ["ffmpeg-video"],
	mxf: ["ffmpeg-video"],
	ogv: ["ffmpeg-video"],
	ogx: ["ffmpeg-video"],
	gxf: ["ffmpeg-video"],
	h264: ["ffmpeg-video"],
	divx: ["ffmpeg-video"],
	swf: ["ffmpeg-video"],
	amv: ["ffmpeg-video"],
	asf: ["ffmpeg-video"],
	nut: ["ffmpeg-video"],
	ivf: ["ffmpeg-video"],
	y4m: ["ffmpeg-video"],
};

export function priorityFor(converter: string, format: string): number {
	const engines = FORMAT_ENGINES[normalize(format)];
	if (!engines) return DEFAULT_PRIORITY;

	const index = engines.indexOf(converter);
	if (index === -1) return DEFAULT_PRIORITY;

	return Math.max(DEFAULT_PRIORITY, PREFERRED_PRIORITY - index);
}

export function applyPriorities(
	converter: string,
	formats: FormatInfo[],
): FormatInfo[] {
	for (const format of formats) {
		if (FORMAT_ENGINES[normalize(format.name)])
			format.priority = priorityFor(converter, format.name);
	}
	return formats;
}
