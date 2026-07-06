# Development

Your new bare-bones project includes minimal organization with a single `main.rs` file and a few assets.

```
project/
├─ assets/ # Any assets that are used by the app should be placed here
├─ src/
│  ├─ main.rs # main.rs is the entry point to your application and currently contains all components for the app
├─ Cargo.toml # The Cargo.toml file defines the dependencies and feature flags for your project
```

### Automatic Tailwind (Dioxus 0.7+)

As of Dioxus 0.7, there no longer is a need to manually install tailwind. Simply `dx serve` and you're good to go!

Automatic tailwind is supported by checking for a file called `tailwind.css` in your app's manifest directory (next to Cargo.toml). To customize the file, use the dioxus.toml:

```toml
[application]
tailwind_input = "my.css"
tailwind_output = "assets/out.css" # also customize the location of the out file!
```

### Tailwind Manual Install

To use tailwind plugins or manually customize tailwind, you can can install the Tailwind CLI and use it directly.

### Tailwind
1. Install npm: https://docs.npmjs.com/downloading-and-installing-node-js-and-npm
2. Install the Tailwind CSS CLI: https://tailwindcss.com/docs/installation/tailwind-cli
3. Run the following command in the root of the project to start the Tailwind CSS compiler:

```bash
npx @tailwindcss/cli -i ./input.css -o ./assets/tailwind.css --watch
```

### Serving Your App

This app is served on **port 3000**. From `apps/splitwise-ui`, run either:

```bash
./serve.sh          # convenience wrapper — always uses --port 3000
# or
dx serve --port 3000
```

> The dev-server port lives on the CLI (`--port`), not in `Dioxus.toml` —
> Dioxus 0.7's config has no serve-port field. `serve.sh` bakes in the flag so
> you don't have to remember it.

To run for a different platform, add the `--platform` flag. E.g.
```bash
dx serve --port 3000 --platform desktop
```

### Mobile notes

Android emulator builds call the API at `http://10.0.2.2:3001`, because
`localhost` inside the emulator points at the emulator itself. Web, desktop and
iOS simulator builds continue to use `http://localhost:3001`.

iOS simulator builds require full Xcode to be selected, not just Command Line
Tools:

```bash
sudo xcode-select -s /Applications/Xcode.app/Contents/Developer
sudo xcodebuild -runFirstLaunch
```
