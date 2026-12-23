# bevy-face

Player faces from short codes: a Bevy 0.20 plugin, an editor, and a command that makes portraits in bulk. Ported from the JavaScript `face-generator` project.

![Portraits of 28 generated players](docs/faces.jpg)

Up close, with skin detail from a scanned head:

![Close-ups of six generated players](docs/closeups.jpg)

## The program

```sh
cargo run -p face-app                       # editor and gallery
cargo run -p face-app -- batch --count 1000 --size 256 --output portraits
cargo run -p face-app -- batch --codes codes.txt
cargo run -p face-app -- batch --lighting stadium --turn 0 --lens 1.5
cargo run -p face-app -- batch --expression smile --gaze left
```

The editor changes every trait, and the gallery offers new faces to start from:

![Editor with a face and its traits](docs/editor.jpg)

![Gallery of random faces](docs/gallery.jpg)

## Codes and traits

New faces have an `SF4` code. On top of the catalog (head, nose, hairstyle, ...) it stores 26 continuous traits from 0 to 100: shades of skin, eyes and hair, pores, moles, redness, dark circles, length, untidiness, waves and frizz of the hair, density of the brows and lashes, patchiness of the beard, sagging, fullness, asymmetry, distinctiveness, and more (`Trait::ALL`).

`SF2` and `SF1` codes of the original project still give exactly the same face. "Add finer traits" in the editor, or `Profile::enriched`, turns one into an `SF3` face, which keeps its head shape. `SF4` faces use the 170 head shapes of the model instead of the first 32; saved `SF3` codes still load and keep their head shape, with the newer skin, eyes, hair, glasses, light and expressions. `Profile::classic` generates faces like the original did, and `Profile::new` generates the new ones, so the same seed or name gives a different face than before; save codes, not names.

There are 16 hairstyles, here on the same face. Each player wears them with a different length, volume and hairline:

![The 16 hairstyles](docs/hairstyles.jpg)

Masculine, feminine and neutral new faces also differ in shape: jaw, chin, brows, nose, lips, neck and shoulders.

Glasses come in five models, and new faces sometimes wear a cap, a knitted hat, a bucket hat or a trilby, with their hair pressed under it. The seed chooses the model of the glasses and the colors; faces with saved codes stay without a hat:

![Five pairs of glasses and five ways to wear a hat](docs/accessories.jpg)

The expression (`Expression::ALL`) and the direction of the eyes (`Gaze::ALL`) belong to the picture. Without a choice, each player has its usual ones:

![Neutral, alert, soft, focused, smile, angry, sad and tired](docs/expressions.jpg)

The place and the lens also belong to the picture, not to the face. Photographs of real places light the faces, except classic ones, and are the background outdoors; the stadium at night is drawn:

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
    let portrait = Portrait::new(profile)
        .in_light(Lighting::Stadium) // studio by default
        .looking(Gaze::Left); // mostly ahead by default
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

- `cargo test` compares identity, geometry, and pictures of classic faces with recordings of the original, and checks the codes and extremes of the finer traits, the expressions, and the gazes. The picture test needs a graphics card. If its driver is not certified for Vulkan, as on Apple computers with Linux, set `WGPU_ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER=1`.
- `node reference/generate.mjs` and `node reference/meshes.mjs` record identity and geometry again.
- `uv run reference/capture.py` takes the 50 pictures in `reference/images` again (about 4 minutes; `--part 1/10` takes five).

Recorded from `face-generator` commit `ef3a0a0`. The scripts look for that project in `/mnt/dev/face-generator`; another path can be given as an argument.

- `tools/build_skin_scan.py` and `tools/build_expressions.py` build the skin images and the added expressions again from their sources; `tools/build_skin_ages.py` does it with the color of the skin at each age, `tools/build_irises.py` with the irises, `tools/build_places.py` with the photographs of places, `tools/build_brows.py` with the eyebrows, `tools/build_accessories.py` (in Blender) with the glasses and hats, and `tools/build_identities.py` with the head shapes of `SF4`.
- `tools/compare_realism.sh <face-app> <folder> [earlier folder]` takes the pictures of a fixed group of faces (`reference/realism-codes.txt`), next to earlier ones, and prints the time. It needs ImageMagick.

## Credits

- Fine skin detail: "Infinite, 3D Head Scan" by Lee Perry-Smith, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), modified. Keep this credit in anything that includes the generator; details in `crates/face-render/data/LICENSE-SCAN.txt`.
- Head model, head shapes and expressions: Google GNM Head, Apache-2.0; see `crates/face-core/data/LICENSE-GNM.txt`.
- Color of the skin at each age: MakeHuman system assets, CC0; see `crates/face-render/data/LICENSE-AGES.txt`.
- Eyebrows modelled hair by hair: Mindfront for MakeHuman, CC0; see `crates/face-core/data/LICENSE-BROWS.txt`.
- Glasses and hats: models by Elvaerwyn, punkduck and Mindfront for MakeHuman, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), modified, and others that are CC0. Keep this credit too; details in `crates/face-core/data/LICENSE-ACCESSORIES.txt`.
- Patterns of the irises: photographs by Thomas Tolkien, Iskra22, Lizapopova143 and Cristian Ibarra Santillan, [CC BY 2.0](https://creativecommons.org/licenses/by/2.0/) and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), modified. Keep this credit too; details in `crates/face-render/data/LICENSE-IRISES.txt`.
- Finest pores and lines of the lips: estimated from pictures made with an image generator (Google Gemini); see `crates/face-render/data/LICENSE-MICRO.txt`.
- Photographs of places: [Poly Haven](https://polyhaven.com), CC0; see `crates/face-render/data/places/LICENSE.txt`.

## License

GPL-2.0-only, inherited from the original. Check the license before distributing a game that includes it.
