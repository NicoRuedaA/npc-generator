# bevy-face

Player faces from short codes: a Bevy 0.20 plugin, an editor, and a command that makes portraits in bulk. Ported from the JavaScript `face-generator` project.

![Portraits of 28 generated players](docs/faces.jpg)

## The program

```sh
cargo run -p face-app                       # editor and gallery
cargo run -p face-app -- batch --count 1000 --size 256 --output portraits
cargo run -p face-app -- batch --codes codes.txt
```

The editor changes every trait, and the gallery offers new faces to start from:

![Editor with a face and its traits](docs/editor.jpg)

![Gallery of random faces](docs/gallery.jpg)

## In a game

```toml
[dependencies]
bevy_face = { path = "../bevy-face/crates/bevy_face" }
```

```rust
app.add_plugins((DefaultPlugins, FacePlugin));

fn show(mut commands: Commands, mut portraits: ResMut<Portraits>, mut images: ResMut<Assets<Image>>) {
    let profile = Profile::from_text("Player name", 24, Presentation::Neutral);
    let code = profile.to_string(); // save this; `code.parse()` loads it back
    let image = portraits.request(&mut images, Portrait::new(profile));
    commands.spawn(Sprite::from_image(image)); // the picture appears shortly after
}
```

`request_live` and `update` change a portrait that is already on screen. `PortraitReady` tells when a picture has arrived. Try `cargo run -p bevy_face --example window`.

## Parts

| Crate | Job |
|---|---|
| `face-core` | Codes, editing, and geometry; knows no engine |
| `face-render` | Draws portraits on any wgpu device |
| `bevy_face` | The plugin |
| `face-app` | The program |

## Pending

- Phase 8: portraits cached between requests and runs, tried in a test game.
- Phase 9: heads inside a 3D world, with the game's lights and simpler versions for the distance.

## Checks

- `cargo test` compares identity, geometry, and pictures with recordings of the original. The picture test needs a graphics card.
- `node reference/generate.mjs` and `node reference/meshes.mjs` record identity and geometry again.
- `uv run reference/capture.py` takes the 50 pictures in `reference/images` again (about 4 minutes; `--part 1/10` takes five).

Recorded from `face-generator` commit `ef3a0a0`. The scripts look for that project in `/mnt/dev/face-generator`; another path can be given as an argument.

## License

GPL-2.0-only, inherited from the original. Check the license before distributing a game that includes it.
