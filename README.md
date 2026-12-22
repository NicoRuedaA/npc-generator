# bevy-face

Player faces from short codes: a Bevy 0.20 plugin, an editor, and a command that makes portraits in bulk. Ported from the JavaScript `face-generator` project.

![Portraits of 28 generated players](docs/faces.jpg)

## The program

```sh
cargo run -p face-app                       # editor and gallery
cargo run -p face-app -- batch --count 1000 --size 256 --output portraits
cargo run -p face-app -- batch --codes codes.txt
cargo run -p face-app -- batch --lighting stadium --turn 0 --lens 1.5
```

The editor changes every trait, and the gallery offers new faces to start from:

![Editor with a face and its traits](docs/editor.jpg)

![Gallery of random faces](docs/gallery.jpg)

## Codes and traits

New faces have an `SF3` code. On top of the catalog (head, nose, hairstyle, ...) it stores 21 continuous traits from 0 to 100: shades of skin, eyes and hair, pores, moles, redness, dark circles, length and untidiness of the hair, patchiness of the beard, sagging, fullness, asymmetry, and more (`Trait::ALL`).

`SF2` and `SF1` codes of the original project still give exactly the same face. "Add finer traits" in the editor, or `Profile::enriched`, turns one into an `SF3` face. `Profile::classic` generates faces like the original did, and `Profile::new` generates the new ones, so the same seed or name gives a different face than before; save codes, not names.

The place and the lens belong to the picture, not to the face:

![The six places: studio, passport, stadium, daylight, overcast and sunset](docs/places.jpg)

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
    let portrait = Portrait::new(profile).in_light(Lighting::Stadium); // studio by default
    let image = portraits.request(&mut images, portrait);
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

- `cargo test` compares identity, geometry, and pictures of classic faces with recordings of the original, and checks the codes and extremes of the finer traits. The picture test needs a graphics card.
- `node reference/generate.mjs` and `node reference/meshes.mjs` record identity and geometry again.
- `uv run reference/capture.py` takes the 50 pictures in `reference/images` again (about 4 minutes; `--part 1/10` takes five).

Recorded from `face-generator` commit `ef3a0a0`. The scripts look for that project in `/mnt/dev/face-generator`; another path can be given as an argument.

## License

GPL-2.0-only, inherited from the original. Check the license before distributing a game that includes it.
