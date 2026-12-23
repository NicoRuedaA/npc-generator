# bevy-face

Player faces, and whole players, from short codes: a Bevy 0.20 plugin, an editor, and a command that makes portraits in bulk. Ported from the JavaScript `face-generator` project.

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
cargo run -p face-app -- batch --body yes --size 1024      # head to toe
cargo run -p face-app -- batch --body yes --clothes street --pose walking
```

The editor changes every trait, and the gallery offers new faces to start from:

![Editor with a face and its traits](docs/editor.jpg)

![Gallery of random faces](docs/gallery.jpg)

## Whole bodies

The same heads also come on a whole body, always dressed. Seven random players, up close and head to toe:

![Seven random players: face and whole body](docs/players.jpg)

The colors of the kit are those of the face code:

![Twelve players in their kit](docs/bodies.jpg)

`--clothes street` dresses them in T-shirt or sweatshirt, trousers or shorts, and court or running shoes, chosen by the seed:

![The same players in street clothes](docs/bodies-street.jpg)

There are seven poses (`Pose::ALL`): standing, ready, waving, celebrating, talking, walking and running. Whoever just stands does so in one of five ways, chosen by the seed: arms hanging, one or both hands on the hips, hands behind the back or clasped in front. The other six poses:

![Six poses](docs/poses.jpg)

"Whole body" in the editor shows the body, with its clothes, pose and measures:

![Editor with a whole body](docs/editor-body.jpg)

- **Measures** (`Measure::ALL`): height in centimeters (140 to 210), and weight, muscle, shoulders, waist and legs from 0 to 100 with the average at 50.
- **Usual body.** Every code already has one, by seed, presentation and age. The mean stature is that of 19-year-olds in Spain: 176.1 cm for men and 162.0 cm for women [1]. Its spread, and the girths of chest, waist and buttocks, come from ANSUR II [2]. New players weigh about as much for their height as professional football players do [6]: a mean body mass index of 23.3 for men and 21.6 for women, measured on 120 of them. Those with older codes keep their usual body.
- **Proportions.** The head follows the stature as in ANSUR II, so players are on average 7.6 heads tall. `Figure::scale` gives the meters per unit of the mesh, because the head keeps its size there and the body changes; `PortraitRenderer::load_figure` takes it with the body.
- **Chosen body.** Changing a measure gives an `SF5` code: the code of the face plus the six measures. The face stays the same, and "Usual body" goes back to the shorter code.
- **Cloth** falls on every body anew, by position based dynamics [3, 4, 5], and always the same way for the same player.

Limits: ANSUR II measured US Army personnel, so it does not represent other populations or players of 16. There are no skirts or dresses. Except when standing, the fingers have one shape per pose.

1. NCD Risk Factor Collaboration, "Height and body-mass index trajectories of school-aged children and adolescents from 1985 to 2019", *The Lancet* 396 (2020), 1511-1524.
2. C. C. Gordon et al., *2012 Anthropometric Survey of U.S. Army Personnel: Methods and Summary Statistics*, NATICK/TR-15/007 (2014).
3. M. Müller et al., "Position Based Dynamics", *J. Vis. Commun. Image R.* 18 (2007).
4. M. Macklin et al., "Small Steps in Physics Simulation", SCA 2019.
5. T.-Y. Kim et al., "Long Range Attachments", SCA 2012.
6. C. Petri et al., *Sports* 12(3):69 (2024), [table 1](https://pmc.ncbi.nlm.nih.gov/articles/PMC10975034): 184 men and 173 women.

## Codes and traits

New faces have an `SF6` code. On top of the catalog (head, nose, hairstyle, ...) it stores 26 continuous traits from 0 to 100: shades of skin, eyes and hair, pores, moles, redness, dark circles, length, untidiness, waves and frizz of the hair, density of the brows and lashes, patchiness of the beard, sagging, fullness, asymmetry, distinctiveness, and more (`Trait::ALL`).

`SF2` and `SF1` codes of the original project still give exactly the same face. "Add finer traits" in the editor, or `Profile::enriched`, turns one into an `SF3` face, which keeps its head shape. `SF4` and `SF6` faces use the 170 head shapes of the model instead of the first 32, and `SF6` ones have the build of an athlete; saved `SF3`, `SF4` and `SF5` codes still load and keep their head shape and measures, with the newer skin, eyes, hair, glasses, light and expressions. `Profile::classic` generates faces like the original did, and `Profile::new` generates the new ones, so the same seed or name gives a different face than before; save codes, not names. Versions of this program before `SF6` cannot read those codes.

There are 16 hairstyles, here on the same face. Each player wears them with a different length, volume and hairline:

![The 16 hairstyles](docs/hairstyles.jpg)

Masculine, feminine and neutral new faces also differ in shape: jaw, chin, brows, nose, lips, neck and shoulders.

Glasses come in five models, and new faces sometimes wear a cap, a knitted hat, a bucket hat or a trilby, with their hair pressed under it. The seed chooses the model of the glasses and the colors; faces with saved codes stay without a hat:

![Five pairs of glasses and five ways to wear a hat](docs/accessories.jpg)

The expression (`Expression::ALL`) and the direction of the eyes (`Gaze::ALL`) belong to the picture. Without a choice, each player has its usual ones:

![Neutral, alert, soft, focused, smile, angry, sad and tired](docs/expressions.jpg)

The place and the lens also belong to the picture, not to the face. Photographs of real places light the faces, except classic ones, and are the background outdoors. The stadium at night is a daytime photograph made dark, with drawn floodlights, lamps and boards:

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

`Portrait::new(profile).standing(Clothes::Kit, Pose::Waving)` shows the whole player instead.

`request_live` and `update` change a portrait that is already on screen. `PortraitReady` tells when a picture has arrived. Try `cargo run -p bevy_face --example window`.

## Parts

| Crate | Job |
|---|---|
| `face-core` | Codes, editing, and geometry; knows no engine |
| `body-core` | Whole bodies under those heads, their clothes and poses; knows no engine |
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
- `tools/build_fabrics.py` builds the cloth from its photographs, `tools/build_wrinkles.py` draws the folds of the expressions, and `tools/build_thickness.py` measures how thick the head is at each point.
- `tools/build_body.py` builds the body from Google's GNM Body v4.0, whose head has the same mesh as the generated ones. `tools/fit_body.py` finds the builds and poses that it uses (`tools/body-fits.json`) in ten reference bodies, which are not part of the repository; `tools/body-poses.json` lists the poses.
- `tools/compare_realism.sh <face-app> <folder> [earlier folder]` takes the pictures of a fixed group of faces (`reference/realism-codes.txt`) up close, small, in every place, with every expression, and as whole players in both clothes and all poses, next to earlier ones, and prints the time and the size of the data. It needs ImageMagick.

## Credits

- Fine skin detail: "Infinite, 3D Head Scan" by Lee Perry-Smith, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), modified. Keep this credit in anything that includes the generator; details in `crates/face-render/data/LICENSE-SCAN.txt`.
- Head model, head shapes and expressions: Google GNM Head, Apache-2.0; see `crates/face-core/data/LICENSE-GNM.txt`.
- Body: Google GNM Body v4.0 (preview), Apache-2.0, modified; see `crates/body-core/data/LICENSE-GNM.txt`. Its builds and poses were fitted to ten bodies and their animations made with [Meshy](https://www.meshy.ai) on a paid plan; none of their meshes or textures are included.
- Color of the skin at each age: MakeHuman system assets, CC0; see `crates/face-render/data/LICENSE-AGES.txt`.
- Eyebrows modelled hair by hair: Mindfront for MakeHuman, CC0; see `crates/face-core/data/LICENSE-BROWS.txt`.
- Glasses and hats: models by Elvaerwyn, punkduck and Mindfront for MakeHuman, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), modified, and others that are CC0. Keep this credit too; details in `crates/face-core/data/LICENSE-ACCESSORIES.txt`.
- Patterns of the irises: photographs by Thomas Tolkien, Iskra22, Lizapopova143 and Cristian Ibarra Santillan, [CC BY 2.0](https://creativecommons.org/licenses/by/2.0/) and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), modified. Keep this credit too; details in `crates/face-render/data/LICENSE-IRISES.txt`.
- Finest pores and lines of the lips: estimated from pictures made with an image generator (Google Gemini); see `crates/face-render/data/LICENSE-MICRO.txt`.
- Photographs of places: [Poly Haven](https://polyhaven.com), CC0; see `crates/face-render/data/places/LICENSE.txt`.
- Cloth and leather: photographs from [Poly Haven](https://polyhaven.com), CC0; see `crates/face-render/data/LICENSE-FABRICS.txt`.
- Folds of the expressions and shoes: own work. Thickness of the head: derived from Google GNM Head, Apache-2.0.

## License

GPL-2.0-only, inherited from the original. Check the license before distributing a game that includes it.
