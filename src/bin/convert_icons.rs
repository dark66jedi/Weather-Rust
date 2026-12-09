use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use resvg::{tiny_skia, usvg};

const SIZE: u32 = 128;

fn convert(svg_path: &Path, png_path: &Path) -> Result<()> {
    let data = std::fs::read(svg_path)?;
    let tree = usvg::Tree::from_data(
        &data,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )?;

    let mut pixmap = tiny_skia::Pixmap::new(SIZE, SIZE).context("could not create the image")?;
    let scale = SIZE as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );

    pixmap.save_png(png_path)?;
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let input_dir = PathBuf::from(args.next().context("missing argument: the SVG folder")?);
    let output_dir = PathBuf::from(args.next().context("missing argument: the PNG folder")?);

    std::fs::create_dir_all(&output_dir)
        .with_context(|| format!("could not create {}", output_dir.display()))?;

    let entries = std::fs::read_dir(&input_dir)
        .with_context(|| format!("could not open {}", input_dir.display()))?;

    let mut count = 0;

    for entry in entries {
        let svg_path = entry?.path();

        if !svg_path.extension().is_some_and(|ext| ext == "svg") {
            continue;
        }

        let name = svg_path.file_stem().context("file has no name")?;
        let png_path = output_dir.join(name).with_extension("png");

        convert(&svg_path, &png_path)
            .with_context(|| format!("could not convert {}", svg_path.display()))?;

        count += 1;
    }

    println!("Converted {count} icons into {}", output_dir.display());

    Ok(())
}
