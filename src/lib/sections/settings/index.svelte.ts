import type { ConversionSpeed } from "#lib/converters/video-formats";
import { DEFAULT_FILENAME_FORMAT } from "#lib/util/consts";
import { readSettings } from "#lib/util/settings";

export { default as Appearance } from "./Appearance.svelte";
export { default as Conversion } from "./Conversion.svelte";
export { default as Privacy } from "./Privacy.svelte";
export { default as Processing } from "./Processing.svelte";

// TODO: clean up settings & button code (componetize)

export interface DefaultFormats {
	image: string;
	video: string;
	audio: string;
	document: string;
}
export type Placement = "device" | "server";

export interface ISettings {
	// where each kind of file is converted unless the file says otherwise
	defaultPlacement: Record<"image" | "audio" | "video" | "doc", Placement>;
	autoFallback: boolean; // try the other place without asking when one fails
	filenameFormat: string;
	defaultFormat: DefaultFormats;
	useDefaultFormat: boolean;
	metadata: boolean;
	fileTypeDetection: boolean; // detect the real format from file contents
	magickQuality: number; // images
	ffmpegVideoSpeed: ConversionSpeed; // videos (local ffmpeg.wasm)
}

export class Settings {
	public static instance = new Settings();

	public settings: ISettings = $state({
		defaultPlacement: {
			image: "device",
			audio: "device",
			video: "server",
			doc: "server",
		},
		autoFallback: true,
		filenameFormat: DEFAULT_FILENAME_FORMAT,
		defaultFormat: {
			image: ".png",
			video: ".mp4",
			audio: ".mp3",
			document: ".docx",
		},
		useDefaultFormat: false,
		metadata: true,
		fileTypeDetection: true,
		magickQuality: 90,
		ffmpegVideoSpeed: "medium",
	});

	public save() {
		localStorage.setItem("settings", JSON.stringify(this.settings));
	}

	public load() {
		const persisted = readSettings<ISettings>();
		this.settings = {
			...this.settings,
			...persisted,
			defaultPlacement: {
				...this.settings.defaultPlacement,
				...persisted.defaultPlacement,
			},
		};
	}
}
