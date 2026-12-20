# svgkit

[![crates.io][package-img]][package-url]
[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2Fsvgkit.json)](https://coveralls.io/github/misty-forge/rusty-crates)

SVG composer and parser for Rust.

Crate [svgkit](https://crates.io/crates/svgkit) is a fork of [svg](https://crates.io/crates/svg) created to continue maintenance after upstream development slowed. It is based on [upstream commit d58e918](https://github.com/bodoni/svg/commit/d58e91878b98f061b280caa0ab95bb460f2e422e).

## Compose an SVG

```rust
use svgkit::Document;
use svgkit::node::element::Path;
use svgkit::node::element::path::Data;

let data = Data::new()
    .move_to((10, 10))
    .line_by((0, 50))
    .line_by((50, 0))
    .line_by((0, -50))
    .close();

let path = Path::new()
    .set("fill", "none")
    .set("stroke", "black")
    .set("stroke-width", 3)
    .set("d", data);

let document = Document::new()
    .set("viewBox", (0, 0, 70, 70))
    .add(path);

svgkit::save("image.svg", &document).unwrap();
```

## Parse an SVG

```rust
use svgkit::node::element::path::{Command, Data};
use svgkit::node::element::tag::Path;
use svgkit::parser::Event;

let path = "image.svg";
let mut content = String::new();
for event in svgkit::open(path, &mut content).unwrap() {
    match event {
        Event::Tag(Path, _, attributes) => {
            let data = attributes.get("d").unwrap();
            let data = Data::parse(data).unwrap();
            for command in data.iter() {
                match command {
                    &Command::Move(..) => { /* … */ },
                    &Command::Line(..) => { /* … */ },
                    _ => {}
                }
            }
        }
        _ => {}
    }
}
```

## License

Distributed under the [MIT license](LICENSE), with the original copyright notice preserved. The [upstream manifest](https://github.com/bodoni/svg/blob/d58e91878b98f061b280caa0ab95bb460f2e422e/Cargo.toml) credits the original authors.

[package-img]: https://img.shields.io/crates/v/svgkit.svg
[package-url]: https://crates.io/crates/svgkit
