use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};
use resvg::tiny_skia;
use resvg::usvg;

use crate::i18n::{self, Lang};

pub const MIN_RASTER_SIZE: u32 = 500;
pub const ICON_SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256, 512];
pub const PREVIEW_SIZE: u32 = 128;

#[derive(Clone)]
pub enum PreparedIcon {
    Svg {
        source_path: PathBuf,
        raw_bytes: Vec<u8>,
        orig_width: f32,
        orig_height: f32,
        preview_rgba: Vec<u8>,
        preview_size: u32,
    },
    Raster {
        source_path: PathBuf,
        square: DynamicImage,
        orig_width: u32,
        orig_height: u32,
        cropped_side: u32,
        preview_rgba: Vec<u8>,
        preview_size: u32,
    },
}

impl PreparedIcon {
    pub fn preview_rgba(&self) -> (&[u8], u32) {
        match self {
            PreparedIcon::Svg {
                preview_rgba,
                preview_size,
                ..
            }
            | PreparedIcon::Raster {
                preview_rgba,
                preview_size,
                ..
            } => (preview_rgba.as_slice(), *preview_size),
        }
    }

    pub fn summary(&self, lang: Lang) -> String {
        match self {
            PreparedIcon::Svg {
                source_path,
                orig_width,
                orig_height,
                ..
            } => {
                let fname = source_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("icon.svg");
                format!(
                    "{fname} — SVG ({:.0}×{:.0}) → scalable + PNG 16..512 px",
                    orig_width, orig_height
                )
            }
            PreparedIcon::Raster {
                source_path,
                orig_width,
                orig_height,
                cropped_side,
                ..
            } => {
                let fname = source_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("image");
                if orig_width == orig_height {
                    i18n::fmt_raster_summary_square(lang, fname, *orig_width, *orig_height)
                } else {
                    i18n::fmt_raster_summary_cropped(
                        lang,
                        fname,
                        *orig_width,
                        *orig_height,
                        *cropped_side,
                    )
                }
            }
        }
    }
}

pub struct InstallReport {
    pub installed_svg: Option<PathBuf>,
    pub installed_pngs: Vec<PathBuf>,
}

/// Load and validate an image file (SVG or raster >= 500x500), crop raster images
/// to their maximal center-inscribed square, and generate an RGBA preview.
pub fn prepare_icon(path: &Path, lang: Lang) -> Result<PreparedIcon, String> {
    let is_svg = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("svg"))
        .unwrap_or(false);

    if is_svg {
        prepare_svg(path)
    } else {
        prepare_raster(path, lang)
    }
}

fn prepare_svg(path: &Path) -> Result<PreparedIcon, String> {
    let raw_bytes = fs::read(path)
        .map_err(|e| format!("Failed to read SVG {}: {e}", path.display()))?;

    let opt = usvg::Options::default();
    let tree = usvg::Tree::from_data(&raw_bytes, &opt)
        .map_err(|e| format!("Invalid SVG file: {e}"))?;

    let size = tree.size();
    let preview_rgba = render_svg_to_rgba(&tree, PREVIEW_SIZE)?;

    Ok(PreparedIcon::Svg {
        source_path: path.to_path_buf(),
        raw_bytes,
        orig_width: size.width(),
        orig_height: size.height(),
        preview_rgba,
        preview_size: PREVIEW_SIZE,
    })
}

fn prepare_raster(path: &Path, lang: Lang) -> Result<PreparedIcon, String> {
    let img = image::open(path)
        .map_err(|e| format!("Failed to open image {}: {e}", path.display()))?;

    let (w, h) = img.dimensions();
    if w < MIN_RASTER_SIZE || h < MIN_RASTER_SIZE {
        return Err(i18n::fmt_raster_too_small(lang, w, h, MIN_RASTER_SIZE));
    }

    let square = crop_max_square(&img);
    let cropped_side = w.min(h);
    let preview_img = square.resize_exact(PREVIEW_SIZE, PREVIEW_SIZE, FilterType::Lanczos3);
    let preview_rgba = preview_img.to_rgba8().into_raw();

    Ok(PreparedIcon::Raster {
        source_path: path.to_path_buf(),
        square,
        orig_width: w,
        orig_height: h,
        cropped_side,
        preview_rgba,
        preview_size: PREVIEW_SIZE,
    })
}

/// Crop the maximal inscribed square centered in `img`.
pub fn crop_max_square(img: &DynamicImage) -> DynamicImage {
    let (w, h) = img.dimensions();
    let side = w.min(h);
    let x = (w - side) / 2;
    let y = (h - side) / 2;
    img.crop_imm(x, y, side, side)
}

/// Render an SVG tree into a `size × size` square RGBA buffer (unpremultiplied)
/// fitted proportionally and centered on a transparent canvas.
fn render_svg_to_pixmap(tree: &usvg::Tree, size: u32) -> Result<tiny_skia::Pixmap, String> {
    let mut pixmap = tiny_skia::Pixmap::new(size, size)
        .ok_or_else(|| format!("Не удалось создать холст {size}×{size}"))?;

    let svg_size = tree.size();
    let sx = size as f32 / svg_size.width().max(1.0);
    let sy = size as f32 / svg_size.height().max(1.0);
    let scale = sx.min(sy);

    let scaled_w = svg_size.width() * scale;
    let scaled_h = svg_size.height() * scale;
    let tx = (size as f32 - scaled_w) / 2.0;
    let ty = (size as f32 - scaled_h) / 2.0;

    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(tree, transform, &mut pixmap.as_mut());

    Ok(pixmap)
}

fn render_svg_to_rgba(tree: &usvg::Tree, size: u32) -> Result<Vec<u8>, String> {
    let pixmap = render_svg_to_pixmap(tree, size)?;
    // tiny_skia stores premultiplied RGBA; convert to straight RGBA for GDK MemoryTexture.
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for px in pixmap.pixels() {
        let c = px.demultiply();
        rgba.push(c.red());
        rgba.push(c.green());
        rgba.push(c.blue());
        rgba.push(c.alpha());
    }
    Ok(rgba)
}

/// Install the prepared icon into the freedesktop hicolor icon theme directory
/// (`~/.local/share/icons/hicolor`) and refresh the GTK icon cache.
pub fn install_icon(
    prepared: &PreparedIcon,
    icon_name: &str,
    hicolor_dir: &Path,
) -> Result<InstallReport, String> {
    let scalable_dir = hicolor_dir.join("scalable/apps");
    let scalable_path = scalable_dir.join(format!("{icon_name}.svg"));

    let mut installed_svg = None;
    let mut installed_pngs = Vec::with_capacity(ICON_SIZES.len());

    match prepared {
        PreparedIcon::Svg { raw_bytes, .. } => {
            fs::create_dir_all(&scalable_dir)
                .map_err(|e| format!("Не удалось создать {}: {e}", scalable_dir.display()))?;
            fs::write(&scalable_path, raw_bytes)
                .map_err(|e| format!("Не удалось записать {}: {e}", scalable_path.display()))?;
            installed_svg = Some(scalable_path);

            let opt = usvg::Options::default();
            let tree = usvg::Tree::from_data(raw_bytes, &opt)
                .map_err(|e| format!("Ошибка разбора SVG: {e}"))?;

            for &size in ICON_SIZES {
                let target_dir = hicolor_dir.join(format!("{size}x{size}/apps"));
                fs::create_dir_all(&target_dir)
                    .map_err(|e| format!("Не удалось создать {}: {e}", target_dir.display()))?;
                let target_path = target_dir.join(format!("{icon_name}.png"));
                let pixmap = render_svg_to_pixmap(&tree, size)?;
                pixmap
                    .save_png(&target_path)
                    .map_err(|e| format!("Не удалось сохранить {}: {e}", target_path.display()))?;
                installed_pngs.push(target_path);
            }
        }
        PreparedIcon::Raster { square, .. } => {
            // Remove any stale SVG with the same name so GNOME does not prefer it over new PNGs.
            if scalable_path.exists() {
                let _ = fs::remove_file(&scalable_path);
            }

            for &size in ICON_SIZES {
                let target_dir = hicolor_dir.join(format!("{size}x{size}/apps"));
                fs::create_dir_all(&target_dir)
                    .map_err(|e| format!("Не удалось создать {}: {e}", target_dir.display()))?;
                let target_path = target_dir.join(format!("{icon_name}.png"));
                let resized = square.resize_exact(size, size, FilterType::Lanczos3);
                resized
                    .save(&target_path)
                    .map_err(|e| format!("Не удалось сохранить {}: {e}", target_path.display()))?;
                installed_pngs.push(target_path);
            }
        }
    }

    refresh_icon_cache(hicolor_dir);

    Ok(InstallReport {
        installed_svg,
        installed_pngs,
    })
}

pub fn refresh_icon_cache(hicolor_dir: &Path) {
    let _ = Command::new("gtk-update-icon-cache")
        .args(["-f", "-t"])
        .arg(hicolor_dir)
        .status();
}

/// Resolve an icon value (absolute path or icon name) to the highest-quality file on disk
/// by checking absolute paths, the user hicolor directory, system hicolor, and `/usr/share/pixmaps`.
pub fn resolve_icon_in_dirs(icon_value: &str, user_hicolor: &Path) -> Option<PathBuf> {
    let trimmed = icon_value.trim();
    if trimmed.is_empty() {
        return None;
    }

    let as_path = Path::new(trimmed);
    if as_path.is_absolute() && as_path.is_file() {
        return Some(as_path.to_path_buf());
    }

    let hicolor_roots = [user_hicolor, Path::new("/usr/share/icons/hicolor")];
    for root in hicolor_roots {
        let svg = root.join(format!("scalable/apps/{trimmed}.svg"));
        if svg.is_file() {
            return Some(svg);
        }
        for &size in ICON_SIZES.iter().rev() {
            let png = root.join(format!("{size}x{size}/apps/{trimmed}.png"));
            if png.is_file() {
                return Some(png);
            }
        }
    }

    for ext in ["svg", "png", "xpm"] {
        let pixmap = Path::new("/usr/share/pixmaps").join(format!("{trimmed}.{ext}"));
        if pixmap.is_file() {
            return Some(pixmap);
        }
    }

    None
}

/// Copy a resolved icon file to `dest`.
pub fn export_icon_file(source: &Path, dest: &Path) -> Result<(), String> {
    fs::copy(source, dest)
        .map(|_| ())
        .map_err(|e| format!("{e}"))
}

/// Check whether `hicolor_dir` contains any installed SVG or PNG icons for `icon_name`.
pub fn has_user_hicolor_icons(icon_name: &str, hicolor_dir: &Path) -> bool {
    let trimmed = icon_name.trim();
    if trimmed.is_empty() {
        return false;
    }
    if hicolor_dir
        .join(format!("scalable/apps/{trimmed}.svg"))
        .is_file()
    {
        return true;
    }
    ICON_SIZES
        .iter()
        .any(|size| hicolor_dir.join(format!("{size}x{size}/apps/{trimmed}.png")).is_file())
}

/// Remove all SVG and PNG icons for `icon_name` from `hicolor_dir` and refresh the icon cache.
pub fn remove_user_hicolor_icons(icon_name: &str, hicolor_dir: &Path) {
    let trimmed = icon_name.trim();
    if trimmed.is_empty() {
        return;
    }

    let svg = hicolor_dir.join(format!("scalable/apps/{trimmed}.svg"));
    if svg.is_file() {
        let _ = fs::remove_file(&svg);
    }
    for &size in ICON_SIZES {
        let png = hicolor_dir.join(format!("{size}x{size}/apps/{trimmed}.png"));
        if png.is_file() {
            let _ = fs::remove_file(&png);
        }
    }

    refresh_icon_cache(hicolor_dir);
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn test_crop_max_square_landscape() {
        let mut img = RgbaImage::new(800, 600);
        // Mark the center pixel (400, 300) red
        img.put_pixel(400, 300, Rgba([255, 0, 0, 255]));
        let cropped = crop_max_square(&DynamicImage::ImageRgba8(img));
        assert_eq!(cropped.dimensions(), (600, 600));
        // Center pixel in cropped image should be at (300, 300)
        assert_eq!(cropped.get_pixel(300, 300), Rgba([255, 0, 0, 255]));
    }

    #[test]
    fn test_prepare_raster_rejects_small_image() {
        let tmp = std::env::temp_dir().join("appicon_test_small.png");
        let img = RgbaImage::new(499, 600);
        img.save(&tmp).unwrap();

        let res = prepare_icon(&tmp, Lang::En);
        let _ = fs::remove_file(&tmp);
        assert!(res.is_err());
    }

    #[test]
    fn test_install_raster_generates_all_sizes() {
        let base = std::env::temp_dir().join("appicon_test_hicolor");
        let _ = fs::remove_dir_all(&base);

        let src = std::env::temp_dir().join("appicon_test_large.png");
        let img = RgbaImage::from_pixel(700, 500, Rgba([40, 120, 220, 255]));
        img.save(&src).unwrap();

        let prepared = prepare_icon(&src, Lang::En).expect("should accept 700x500 image");
        let report = install_icon(&prepared, "demo-app", &base).expect("install should succeed");

        assert!(report.installed_svg.is_none());
        assert_eq!(report.installed_pngs.len(), ICON_SIZES.len());
        for &size in ICON_SIZES {
            let p = base.join(format!("{size}x{size}/apps/demo-app.png"));
            assert!(p.exists(), "missing {}", p.display());
            let loaded = image::open(&p).unwrap();
            assert_eq!(loaded.dimensions(), (size, size));
        }

        // resolve_icon_in_dirs should pick the largest PNG (512x512)
        let resolved = resolve_icon_in_dirs("demo-app", &base).unwrap();
        assert_eq!(resolved, base.join("512x512/apps/demo-app.png"));

        let _ = fs::remove_file(&src);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_install_svg_generates_scalable_and_pngs() {
        let base = std::env::temp_dir().join("appicon_test_hicolor_svg");
        let _ = fs::remove_dir_all(&base);

        let src = std::env::temp_dir().join("appicon_test_icon.svg");
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128"><rect width="128" height="128" rx="24" fill="#3584e4"/></svg>"##;
        fs::write(&src, svg).unwrap();

        let prepared = prepare_icon(&src, Lang::En).expect("should accept SVG");
        let report = install_icon(&prepared, "demo-svg", &base).expect("install should succeed");

        assert!(report.installed_svg.unwrap().exists());
        assert_eq!(report.installed_pngs.len(), ICON_SIZES.len());
        for &size in ICON_SIZES {
            let p = base.join(format!("{size}x{size}/apps/demo-svg.png"));
            assert!(p.exists(), "missing {}", p.display());
            let loaded = image::open(&p).unwrap();
            assert_eq!(loaded.dimensions(), (size, size));
        }

        // resolve_icon_in_dirs should prefer scalable SVG over PNGs
        let resolved = resolve_icon_in_dirs("demo-svg", &base).unwrap();
        assert_eq!(resolved, base.join("scalable/apps/demo-svg.svg"));
        assert!(has_user_hicolor_icons("demo-svg", &base));

        remove_user_hicolor_icons("demo-svg", &base);
        assert!(!has_user_hicolor_icons("demo-svg", &base));

        let _ = fs::remove_file(&src);
        let _ = fs::remove_dir_all(&base);
    }
}
