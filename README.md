<p align="center">
  <img src="static/brand/chrysalis-mark.svg" alt="Chrysalis mark" height="100">
</p>
<h1 align="center">Chrysalis</h1>

Chrysalis is a fork of [VERT](https://github.com/VERT-sh/VERT), the open-source file converter. A chrysalis is the stage where one thing becomes another, which is what this app does to files. Every file can be converted on your device with WebAssembly or on your own worker nodes, whichever you choose.

It is built in Svelte and TypeScript. The name lives in `APP_NAME` in `src/lib/util/consts.ts` (plus `static/manifest.json` and the social card, see `scripts/brand/`).

## What is different from VERT

- New name, mark and jade and gold colours.
- No donation, sponsor or Discord prompts, and no analytics.
- No calls to VERT's public servers, and no vertd: its place is taken by the worker.
- A conversion worker in Rust for office documents, PDFs, pictures, audio and video, with optional target sizes (`worker/`).
- "On device" or "Server processing" per file, with a default per kind of file in Settings.
- Worker nodes in Settings, with failover to the next one (`deploy/`).

## Features

- Convert files directly on your device using WebAssembly\*
- No file or file size limits
- Convert images, audio, documents, and video\*
- Supports over **250+** file formats
- Conversion settings
- User-friendly interface built with Svelte

<sup>\* Large or unusual videos convert faster and more reliably on a worker.</sup>

## Documentation

- [FAQ](./docs/FAQ.md)
- [Getting Started](./docs/GETTING_STARTED.md)
- [Your own server and worker nodes](./deploy/README.md)
- [Using Docker](./docs/DOCKER.md)

## Source and licence

Source of this copy: [github.com/cedarRed123/chrysalis](https://github.com/cedarRed123/chrysalis).

Based on [VERT](https://github.com/VERT-sh/VERT) by the VERT developers. Like VERT, it is licensed under the AGPL-3.0 License; please see the [LICENSE](LICENSE) file for details.
