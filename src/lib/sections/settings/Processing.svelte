<script lang="ts">
	import { PUB_WORKER_URL } from "$app/env/public";
	import { base } from "#lib/util/base";
	import Panel from "#lib/components/visual/Panel.svelte";
	import { effects } from "#lib/store/index.svelte";
	import { ServerIcon, TrashIcon } from "@lucide/svelte";
	import clsx from "clsx";
	import { onMount } from "svelte";
	import type { ISettings, Placement } from "./index.svelte";

	const { settings = $bindable() }: { settings: ISettings } = $props();

	type Node = {
		name: string;
		address: string;
		online?: boolean;
		current?: boolean;
	};
	type State = {
		mode: string;
		nodes: Node[];
		localOnline: boolean;
		localCurrent: boolean;
	};

	const kinds = [
		["image", "Images"],
		["audio", "Audio"],
		["video", "Video"],
		["doc", "Documents"],
	] as const;
	const places: [Placement, string][] = [
		["device", "On device"],
		["server", "Server"],
	];
	const modes = [
		["nodes-first", "Nodes first, this server as backup"],
		["local-only", "This server only"],
		["nodes-only", "Nodes only"],
	];

	let data = $state<State | null>(null);
	let message = $state("");
	let busy = $state(false);
	let supported = $state(true); // false when this install has no node service
	let name = $state("");
	let address = $state("");

	async function request(body?: { mode: string; nodes: Node[] }) {
		busy = true;
		message = "";
		try {
			const res = await fetch(`${base}/nodes`, {
				method: body ? "POST" : "GET",
				headers: body
					? { "X-Chrysalis": "1", "Content-Type": "application/json" }
					: {},
				body: body ? JSON.stringify(body) : undefined,
			});
			if (!res.headers.get("Content-Type")?.includes("json")) {
				supported = false;
				return false;
			}
			const json = await res.json();
			if (!res.ok) throw new Error(json.error);
			data = json;
			return true;
		} catch (e) {
			message = `Couldn't ${body ? "save" : "load the worker nodes"}: ${(e as Error).message}`;
			return false;
		} finally {
			busy = false;
		}
	}

	const save = (mode: string, nodes: Node[]) =>
		request({
			mode,
			nodes: nodes.map(({ name, address }) => ({ name, address })),
		});

	async function add() {
		if (!data) return;
		if (await save(data.mode, [...data.nodes, { name, address }])) {
			name = "";
			address = "";
		}
	}

	onMount(() => {
		if (PUB_WORKER_URL) void request();
	});
</script>

{#snippet status(online?: boolean, current?: boolean)}
	<span class="whitespace-nowrap text-sm text-muted">
		<span
			class="mr-1 inline-block h-2.5 w-2.5 rounded-full"
			style:background={!online
				? "#ef4444"
				: current
					? "#22c55e"
					: "#f59e0b"}
		></span>
		{!online ? "Offline" : current ? "Online" : "Needs update"}
	</span>
{/snippet}

<Panel class="flex flex-col gap-8 p-6">
	<h2 class="text-2xl font-bold">
		<ServerIcon
			size="40"
			class="-mt-1 mr-2 inline-block overflow-visible rounded-full bg-accent-red p-2"
			color="black"
		/>
		Processing
	</h2>

	{#if !PUB_WORKER_URL}
		<p class="text-sm font-normal text-muted">
			Every file is converted on your device. This install has no
			conversion server; deploy/README.md in the source code explains how
			to add one.
		</p>
	{:else}
		<div class="flex flex-col gap-4">
			<div class="flex flex-col gap-2">
				<p class="text-base font-bold">Where files are converted</p>
				<p class="text-sm font-normal text-muted">
					The default for new files. You can change it for one file in
					its Settings. If the chosen place can't make a format, the
					other one is used.
				</p>
			</div>
			{#each kinds as [kind, label] (kind)}
				<div class="flex items-center justify-between gap-3">
					<span class="text-base">{label}</span>
					<div
						class="flex gap-2"
						role="radiogroup"
						aria-label={label}
					>
						{#each places as [value, text] (value)}
							<button
								role="radio"
								aria-checked={settings.defaultPlacement[
									kind
								] === value}
								class={clsx(
									"btn rounded-lg px-3 py-3 text-sm text-black dynadark:text-white",
									!$effects && "!scale-100",
									settings.defaultPlacement[kind] === value &&
										"selected",
								)}
								onclick={() =>
									(settings.defaultPlacement[kind] = value)}
							>
								{text}
							</button>
						{/each}
					</div>
				</div>
			{/each}
			<div class="flex items-center justify-between gap-3">
				<span class="text-base">If that fails</span>
				<div
					class="flex gap-2"
					role="radiogroup"
					aria-label="If that fails"
				>
					{#each [[true, "Use the other"], [false, "Ask first"]] as const as [value, text] (text)}
						<button
							role="radio"
							aria-checked={settings.autoFallback === value}
							class={clsx(
								"btn rounded-lg px-3 py-3 text-sm text-black dynadark:text-white",
								!$effects && "!scale-100",
								settings.autoFallback === value && "selected",
							)}
							onclick={() => (settings.autoFallback = value)}
						>
							{text}
						</button>
					{/each}
				</div>
			</div>
		</div>

		<div class="flex flex-col gap-4">
			<div class="flex flex-col gap-2">
				<p class="text-base font-bold">Worker nodes</p>
				<p class="text-sm font-normal text-muted">
					Computers that do the server conversions, tried in this
					order. Each runs the Chrysalis worker with the same token as
					this server. This applies to every device that uses
					Chrysalis.
				</p>
			</div>

			{#if !supported}
				<p class="text-sm text-muted">
					Node management isn't set up on this server. See
					deploy/README.md in the source code.
				</p>
			{:else if data}
				<label class="flex flex-col gap-1">
					<span class="text-sm font-bold">Which computers to use</span
					>
					<select
						class="rounded-lg bg-button p-3 text-base"
						value={data.mode}
						disabled={busy}
						onchange={(e) =>
							save(e.currentTarget.value, data!.nodes)}
					>
						{#each modes as [value, label] (value)}
							<option {value}>{label}</option>
						{/each}
					</select>
				</label>

				{#if !data.nodes.length}
					<p class="text-sm text-muted">
						No nodes yet, so this server does all the work.
					</p>
				{/if}
				{#each data.nodes as node (node.address)}
					<div class="flex items-center justify-between gap-3">
						<div class="min-w-0">
							<p class="text-base">{node.name}</p>
							<p class="truncate text-sm text-muted">
								{node.address}
							</p>
						</div>
						<div class="flex items-center gap-3">
							{@render status(node.online, node.current)}
							<button
								class="btn rounded-lg p-3"
								aria-label="Remove {node.name}"
								disabled={busy}
								onclick={() =>
									save(
										data!.mode,
										data!.nodes.filter((n) => n !== node),
									)}
							>
								<TrashIcon size="18" />
							</button>
						</div>
					</div>
				{/each}
				<div class="flex items-center justify-between">
					<p class="text-base">This server</p>
					{@render status(data.localOnline, data.localCurrent)}
				</div>

				<div class="flex flex-col gap-2">
					<input
						class="rounded-lg bg-button p-3 text-base"
						aria-label="Node name"
						placeholder="Node name"
						bind:value={name}
					/>
					<input
						class="rounded-lg bg-button p-3 text-base"
						aria-label="Node address"
						placeholder="IP address and port, e.g. 192.168.1.20:8080"
						bind:value={address}
					/>
					<div class="flex gap-3">
						<button
							class="btn flex-1 rounded-lg p-3"
							disabled={busy || !name || !address}
							onclick={add}>Add node</button
						>
						<button
							class="btn flex-1 rounded-lg p-3"
							disabled={busy}
							onclick={() => request()}>Check again</button
						>
					</div>
				</div>
			{:else if !message}
				<p class="text-sm text-muted">Checking the nodes…</p>
			{/if}

			{#if message}
				<p class="text-sm text-failure" role="alert">{message}</p>
				{#if !data}
					<button
						class="btn rounded-lg p-3"
						disabled={busy}
						onclick={() => request()}>Try again</button
					>
				{/if}
			{/if}
		</div>
	{/if}
</Panel>
