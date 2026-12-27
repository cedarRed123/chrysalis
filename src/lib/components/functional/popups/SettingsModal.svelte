<script lang="ts">
	/* eslint-disable @typescript-eslint/no-explicit-any */
	import {
		ChevronDownIcon,
		ServerIcon,
		SettingsIcon,
		SmartphoneIcon,
	} from "@lucide/svelte";
	import Dropdown from "../Dropdown.svelte";
	import FancyInput from "../FancyInput.svelte";
	import Modal from "./Modal.svelte";
	import { m } from "#lib/paraglide/messages";
	import type { VertFile } from "#lib/types";
	import { effects, files } from "#lib/store/index.svelte";
	import { canFit } from "#lib/converters/worker/worker.svelte";
	import type { Placement } from "#lib/sections/settings/index.svelte";
	import { canonicalCodecName } from "#lib/converters/codec-labels";
	import { log, error } from "#lib/util/logger.svelte";
	import type {
		ConversionSettings,
		SettingCategories,
		SettingDefinition,
	} from "#lib/types/conversion-settings";
	import clsx from "clsx";
	import { animateHeight, duration, fade } from "#lib/util/animation";
	import { quintOut } from "svelte/easing";

	type Props = {
		file: VertFile | undefined;
		onclose?: () => void;
	};

	let { file, onclose }: Props = $props();
	const allFilesValue = "all-files";
	let selectedFileId = $derived<string>(file?.id ?? allFilesValue);
	let targetFile = $derived(
		selectedFileId === allFilesValue
			? files.files[0]
			: files.files.find((f) => f.id === selectedFileId),
	);

	$effect(() => {
		if (file) selectedFileId = file.id;
		else selectedFileId = allFilesValue;
	});

	const fileOptions = $derived([
		{
			value: allFilesValue,
			label: m["convert.settings.all_files"](),
		},
		...files.files.map((f: VertFile) => ({
			value: f.id,
			label: f.name,
		})),
	]);

	const places = [
		{ value: "device", label: "On device", icon: SmartphoneIcon },
		{ value: "server", label: "Server processing", icon: ServerIcon },
	] as const;

	// the picked place, or the file's current one until the user picks
	let picked = $state<Placement | null>(null);
	let showMore = $state(false);

	const allFiles = $derived(selectedFileId === allFilesValue);
	const possible = (place: Placement) =>
		allFiles
			? files.files.some((f) => f.engineIn(place))
			: !!targetFile?.engineIn(place);
	const place = $derived.by((): Placement => {
		const wanted = picked ?? targetFile?.placement ?? "device";
		const other = wanted === "device" ? "server" : "device";
		return possible(wanted) || !possible(other) ? wanted : other;
	});
	const engine = $derived(targetFile?.engineIn(place));
	const canShrink = $derived(
		allFiles
			? files.files.some((f) => !f.isZip() && canFit(f.to))
			: !!targetFile && !targetFile.isZip() && canFit(targetFile.to),
	);

	let settings = $state<ConversionSettings>({});
	let selectedTab = $state<string | null>(null);
	let loadedSettings = $state<{
		fileId: string | undefined;
		categories: SettingCategories;
	}>({ fileId: undefined, categories: {} });
	const settingsReady = $derived(
		!targetFile ||
			targetFile.isZip() ||
			!engine ||
			loadedSettings.fileId === targetFile.id,
	);
	const availableCategories = $derived(
		settingsReady ? loadedSettings.categories : {},
	);

	// resolve a value against a setting's options, translating codec aliases (e.g. mediabunny's "avc" is vertd's "h264")
	const resolveSettingValue = (
		value: unknown,
		setting: SettingDefinition,
	) => {
		const options = setting.options ?? [];
		if (options.some((option) => option.value === value)) return value;

		const match = options.find(
			(option) =>
				canonicalCodecName(String(option.value)) ===
				canonicalCodecName(String(value)),
		);

		return match?.value ?? setting.default;
	};

	// drop/translate values that the given settings don't support
	const sanitizeSettings = (
		current: ConversionSettings,
		categories: SettingCategories,
	) => {
		const sanitized = { ...current };

		for (const setting of Object.values(categories).flat()) {
			if (
				setting.type !== "select" ||
				sanitized[setting.key] === undefined
			)
				continue;

			const resolved = resolveSettingValue(
				sanitized[setting.key],
				setting,
			);
			if (resolved === undefined) delete sanitized[setting.key];
			else sanitized[setting.key] = resolved;
		}

		return sanitized;
	};

	const settingTabs = $derived(
		settingsReady && engine
			? Object.fromEntries(
					Object.entries(availableCategories).filter(
						([, settings]) => settings.length > 0,
					),
				)
			: {},
	);

	const activeTab = $derived.by(() => {
		const tabs = Object.keys(settingTabs);
		if (selectedTab && tabs.includes(selectedTab)) return selectedTab;
		return tabs[0] ?? "";
	});

	const getTabLabel = (tab: string) => {
		const key = tab.toLowerCase();
		if (key === "general") return m["convert.settings.tabs.general"]();
		if (key === "video") return m["convert.settings.tabs.video"]();
		if (key === "audio") return m["convert.settings.tabs.audio"]();
		if (key === "image") return m["convert.settings.tabs.image"]();
		return tab;
	};

	$effect(() => {
		const currentFile = targetFile;
		const currentConverter = engine?.name;
		let cancelled = false;

		if (!currentFile || !currentConverter || currentFile.isZip()) return;

		void currentFile
			.getAvailableSettings(currentFile, currentConverter)
			.then((categories) => {
				if (cancelled) return;

				loadedSettings = { fileId: currentFile.id, categories };
				const sanitized = sanitizeSettings(settings, categories);
				for (const key of Object.keys(settings)) {
					if (!(key in sanitized)) delete settings[key];
				}
				for (const [key, value] of Object.entries(sanitized)) {
					if (settings[key] !== value) settings[key] = value;
				}
			})
			.catch((cause: unknown) => {
				if (cancelled) return;
				// mark as loaded so the modal doesn't stay blank on failure
				loadedSettings = { fileId: currentFile.id, categories: {} };
				error(
					["settings", "modal"],
					`failed to load settings for ${currentFile.name}: ${cause}`,
				);
			});

		return () => {
			cancelled = true;
		};
	});

	const handleSettingChange = (key: string, value: any) => {
		settings[key] = value;
	};

	const applySettings = async () => {
		const reference = targetFile;
		if (!reference) return;
		const targets = allFiles
			? files.files
			: files.files.filter((f) => f.id === selectedFileId);

		for (const file of targets) {
			if (file.isZip()) continue;
			try {
				const next: ConversionSettings = {
					...file.conversionSettings,
					placement: place,
				};
				delete next.converter; // the app picks the engine for the chosen place
				if (settings.targetMb !== undefined && canFit(file.to))
					next.targetMb = settings.targetMb;

				// codec and quality choices only make sense for files of the same kind
				const converter = file.engineIn(place);
				if (converter && file.kind === reference.kind) {
					const categories =
						await converter.getAvailableSettings(file);
					const all = Object.values(categories).flat();
					const keys = new Set(all.map((setting) => setting.key));
					Object.assign(
						next,
						Object.fromEntries(
							all.map((setting) => [
								setting.key,
								setting.default,
							]),
						),
						Object.fromEntries(
							Object.entries({
								...sanitizeSettings(
									file.conversionSettings,
									categories,
								),
								...sanitizeSettings(settings, categories),
							}).filter(([key]) => keys.has(key)),
						),
					);
				}
				file.conversionSettings = next;
				file.result = null;
				files.preloadConverters(file);
				log(
					["settings", "modal"],
					`applied settings for ${file.name}: ${JSON.stringify(next)}`,
				);
			} catch (e) {
				error(
					["settings", "modal"],
					`failed to apply settings for ${file.name}: ${e}`,
				);
			}
		}
	};
</script>

<Modal
	icon={SettingsIcon}
	title={m["convert.settings.title"]()}
	color="purple"
	buttons={[
		{
			text: m["convert.settings.cancel"](),
			action: () => onclose?.(),
		},
		{
			text: m["convert.settings.apply"](),
			action: async () => {
				await applySettings();
				onclose?.();
			},
			primary: true,
		},
	]}
	onclose={() => onclose?.()}
>
	<div class="flex max-h-[calc(100vh-225px)] flex-col gap-8 overflow-y-auto">
		{#if targetFile}
			<div class="w-full text-base">
				{m["convert.settings.description"]()}
				<Dropdown
					options={fileOptions}
					selected={selectedFileId}
					style="inline"
					onselect={(value) => {
						selectedFileId = value;
						settings = {};
						picked = null;
					}}
				/>
			</div>

			{#if !targetFile.isZip() || allFiles}
				<div class="flex flex-col gap-2">
					<div
						class="grid grid-cols-2 gap-3"
						role="radiogroup"
						aria-label="Where to convert"
					>
						{#each places as { value, label, icon: Icon } (value)}
							<button
								role="radio"
								aria-checked={place === value}
								disabled={!possible(value)}
								class={clsx(
									"flex min-h-20 flex-col items-center justify-center gap-1 rounded-xl border-2 border-button p-3 text-center text-base disabled:opacity-40",
									place === value &&
										"bg-accent-purple text-black",
									$effects && "transition",
								)}
								onclick={() => (picked = value)}
							>
								<Icon size="22" />
								{label}
							</button>
						{/each}
					</div>
					{#if !allFiles && !(possible("device") && possible("server"))}
						<p class="text-sm text-muted">
							{possible("server")
								? `Only your server can turn ${targetFile.from} into ${targetFile.to}.`
								: `Your server can't turn ${targetFile.from} into ${targetFile.to}, so this runs on your device.`}
						</p>
					{/if}
				</div>
			{/if}

			{#if canShrink}
				<label class="flex flex-col gap-1 text-base">
					<span class="font-medium">Target size (MB)</span>
					<input
						class="rounded-lg bg-panel-alt p-3"
						type="number"
						inputmode="decimal"
						min="0"
						step="0.1"
						placeholder="Off"
						value={settings.targetMb ??
							targetFile.conversionSettings.targetMb ??
							""}
						oninput={(e) =>
							(settings.targetMb = Number(e.currentTarget.value))}
					/>
					<span class="text-xs text-muted">
						Shrinks the result to fit. This step always runs on your
						server.
					</span>
				</label>
			{/if}

			{#if Object.keys(settingTabs).length > 0}
				<button
					class="flex w-full items-center justify-between rounded-lg bg-button p-3 text-base"
					aria-expanded={showMore}
					onclick={() => (showMore = !showMore)}
				>
					Codec and quality
					<ChevronDownIcon
						size="20"
						class={clsx(
							$effects && "transition-transform",
							showMore && "rotate-180",
						)}
					/>
				</button>
			{/if}

			{#if showMore && Object.keys(settingTabs).length > 1}
				<div class="flex items-center justify-between">
					{#each Object.keys(settingTabs) as tab (tab)}
						<button
							class={clsx(
								"hover:text-muted/20 flex-grow border-b-2 pb-2 text-lg capitalize",
								activeTab === tab
									? "border-b-accent text-accent"
									: "border-b-separator text-muted",
							)}
							onclick={() => (selectedTab = tab)}
						>
							{getTabLabel(tab)}
						</button>
					{/each}
				</div>
			{/if}

			{#if showMore}<div use:animateHeight>
					{#key activeTab}
						<div
							class="pb-2"
							in:fade={{ duration, easing: quintOut }}
							out:fade={{ duration, easing: quintOut }}
						>
							{#if !settingsReady}
								<!-- tabs still loading-->
							{:else if availableCategories[activeTab]?.length}
								<div class="grid grid-cols-2 gap-4">
									{#each availableCategories[activeTab] as setting (setting.key)}
										{@const fullWidth =
											setting.forceFullWidth ||
											setting.type === "boolean"}
										<div
											class={clsx(
												"flex min-w-0 gap-2",
												fullWidth && "col-span-2",
												setting.type === "boolean"
													? "flex-row justify-between"
													: "flex-col",
											)}
										>
											<p class="text-sm font-bold">
												{setting.label}
											</p>
											{#if setting.description}
												<p
													class="mt-1 text-xs text-muted"
												>
													{setting.description}
												</p>
											{/if}
											{#if setting.type === "select"}
												<Dropdown
													options={setting.options?.map(
														(opt) =>
															typeof opt ===
															"string"
																? {
																		value: opt,
																		label: opt,
																	}
																: opt,
													) || []}
													selected={resolveSettingValue(
														settings[setting.key] ??
															targetFile
																.conversionSettings[
																setting.key
															] ??
															setting.default,
														setting,
													)}
													style="settings"
													onselect={(value) =>
														handleSettingChange(
															setting.key,
															value,
														)}
													disabled={setting.disabled}
												/>
											{:else if setting.type === "boolean"}
												<FancyInput
													type="checkbox"
													checked={settings[
														setting.key
													] ??
														targetFile
															.conversionSettings[
															setting.key
														] ??
														setting.default}
													onchange={(e: any) =>
														handleSettingChange(
															setting.key,
															e.currentTarget
																.checked,
														)}
													disabled={setting.disabled}
												/>
											{:else if setting.type === "range"}
												{@const rangeValue = (settings[
													setting.key
												] ??
													targetFile
														.conversionSettings[
														setting.key
													] ??
													setting.default ??
													setting.min ??
													0) as number}
												{@const rangeLabel =
													setting.options?.[
														rangeValue
													]?.label ?? rangeValue}
												<div
													class="mt-2 flex items-center gap-2"
												>
													<input
														type="range"
														min={setting.min}
														max={setting.max}
														step={setting.step}
														value={rangeValue}
														class="range-slider w-full"
														oninput={(e) =>
															handleSettingChange(
																setting.key,
																e.currentTarget
																	.valueAsNumber,
															)}
														disabled={setting.disabled}
													/>
													<span
														class="w-full max-w-28 text-right text-sm"
														>{rangeLabel}</span
													>
												</div>
											{:else}
												<FancyInput
													type={setting.type}
													value={settings[
														setting.key
													] ??
														targetFile
															.conversionSettings[
															setting.key
														] ??
														setting.default}
													placeholder={setting.placeholder}
													oninput={(e: any) =>
														handleSettingChange(
															setting.key,
															e.currentTarget
																.value,
														)}
													disabled={setting.disabled}
												/>
											{/if}
										</div>
									{/each}
								</div>
							{/if}
						</div>
					{/key}
				</div>{/if}
		{/if}
	</div>
</Modal>
