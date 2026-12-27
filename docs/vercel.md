## Deploying Chrysalis on Vercel

### 1. Click the Vercel Deploy Button

[![Deploy with Vercel](https://vercel.com/button)](https://vercel.com/new/clone?repository-url=https://github.com/cedarRed123/chrysalis&project-name=chrysalis&repository-name=chrysalis)

### 2. Configure build settings

| Setting            | Value          |
|-------------------|-----------------|
| Framework Preset   | `SvelteKit`    |
| Build Command      | `bun run build`|
| Output Directory   | `build`        |
| Install Command    | `bun install`  |

### 3. Set environment variables

| Variable                            | Example value | Description |
|-------------------------------------|---------------|-------------|
| `PUB_ENV`                           | `production`  | Application environment |
| `PUB_DISABLE_FAILURE_BLOCKS`        | `false`       | `true` never blocks a video after repeated failures |
| `PUB_WORKER_URL`                    | *(empty)*     | Vercel can't run the worker, so conversions happen in the browser |

### 4. Deploy

Click **Deploy**. Vercel will build the project with SvelteKit using the settings above.  

This method uses Vercel’s native build system and is easy to update and maintain.
