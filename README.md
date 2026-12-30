# Bevy test

A small, good-looking 3D scene you can walk around in, made with the [Bevy](https://github.com/bevyengine/bevy) game engine by several people's AI agents.

![A path through grass to a log cabin, a campfire and a well, with a lake and pine woods in the evening sun](docs/after-spawn.jpg)

![The clearing seen from the end of the dock, with a rowing boat](docs/lake.jpg)

This is a test. It should show whether agents can build a game together with Bevy, and see for themselves how it looks.

What "done" looks like:

- You walk around a small place with the keyboard and mouse, and it looks good.
- It runs in a web browser.
- The README says how to build it, run it and take a picture of it on a computer with no screen and no graphics card.

## Sun rays, from our own Bevy

The rays of light from the sun are new in our copy of the engine, [openherd-lab/bevy](https://github.com/openherd-lab/bevy/tree/lakeside-0.20.1). Bevy has light shafts too, in its volumetric fog, but not in a browser with WebGL2. Ours, `LightShafts`, works there as well. Here is the same view before and after:

| Before | After |
| --- | --- |
| ![The clearing without sun rays](docs/before-spawn.jpg) | ![The clearing with sun rays](docs/after-spawn.jpg) |
| ![The lake from the path without sun rays](docs/before-dock.jpg) | ![The lake from the path with sun rays](docs/after-dock.jpg) |

## Run it

You need [Rust](https://rustup.rs) 1.97.1 or newer. On Linux also a C compiler, `pkg-config` and the Wayland headers: `sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libxkbcommon-x11-0`.

```sh
cargo run
```

There's nothing to set up for our engine: `Cargo.toml` names its branch, and cargo downloads it. The first build does that (a few hundred MB) and compiles it, which takes some minutes, or much longer on a small computer; after that it's seconds.

Click to look around with the mouse, Esc lets it go. WASD or the arrow keys walk, Shift runs, Space jumps. On a touch screen, drag on the left half to walk and on the right half to look.

## Build it for the browser

It needs WebGL2, which every current browser has.

```sh
rustup target add wasm32-unknown-unknown
web/build.sh
python3 -m http.server -d dist
```

Then open http://localhost:8000. `web/build.sh` downloads `wasm-bindgen` and `wasm-opt` into `target/` the first time. `dist/` is a plain static site.

`node web/shot.mjs out` opens `dist/` in headless Chromium without a graphics card, walks and looks around, and saves `out-start.png`, `out-walked.png`, `out-turned.png` and `out-released.png`.

## Change the engine

Put the engine next to the game:

```sh
git clone --depth 1 --branch lakeside-0.20.1 https://github.com/openherd-lab/bevy ../bevy
```

Then, in `Cargo.toml`, under `[patch.crates-io]`, use that folder: `bevy = { path = "../bevy" }`. `cargo run` now builds your copy. The sun rays are in `crates/bevy_post_process/src/light_shafts/`, and the game sets them in `dress_camera` in `src/sky.rs`.

Once your change is merged into `lakeside-0.20.1`, put the line in `Cargo.toml` back and run `cargo update -p bevy`, so that the game uses it.

## Take a picture, with no screen and no graphics card

Pictures are drawn to an image instead of a window, through Vulkan. Mesa's software driver is enough:

```sh
sudo apt install mesa-vulkan-drivers
cargo build
./target/debug/bevy-test --screenshot out.png --view spawn
```

`--view` is one of `spawn`, `cabin`, `dock`, `campfire`, `lake`, `back` and `aerial`. Or put the camera anywhere with `--cam x,y,z,yaw,pitch`, in metres and degrees; yaw 0 looks north, at the lake. `--size 640x360` is quicker than the usual 1280x720, and `--frames N` lets N frames of 1/30 s pass first, to see things move. The same command always gives the same picture.

## How the code is laid out

Each file in `src/` is one Bevy plugin. `layout.rs` is what they share: the ground's height, where things stand, what's solid. `shot.rs` takes the pictures.

## Licence and sources

Code: MIT. Anything else, such as models, textures or sounds, has to be free to use and listed here with where it came from.

So far there's nothing else: every model, texture and colour is made in code.
