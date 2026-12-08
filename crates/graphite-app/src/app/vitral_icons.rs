//! Phase 2 bridge for loading SVG and raster icons into Vitral widgets (`vitral::render::Svg`
//! and `vitral::core::Bitmap`) while preserving Graphite's path-confinement security checks.

use crate::app::error_log::{self, ErrorLogger, ErrorSeverity};
use std::path::{Path, PathBuf};
use vitral::render::{Svg, SvgError};

const MAX_ICON_BYTES: u64 = 1 << 20;

/// Resolves `path` only when it exists and stays inside the canonical `root` directory.
fn confined_path(path: &Path, root: &Path) -> Option<PathBuf> {
    let canonical_root = root.canonicalize().ok()?;
    let canonical_path = path.canonicalize().ok()?;
    canonical_path
        .starts_with(&canonical_root)
        .then_some(canonical_path)
}

/// Parses an inline SVG string for built-in Graphite UI icons rendered through `vitral::svg`.
#[allow(dead_code)]
pub(crate) fn vitral_svg_from_str(source: &str) -> Result<Svg, SvgError> {
    Svg::from_str(source)
}

/// Loads an SVG icon from an icon theme directory, enforcing path confinement and size limits.
/// Parse failures are recorded at `Low` severity via `app::error_log`.
#[allow(dead_code)]
pub(crate) fn load_vitral_svg(path: &Path, root: &Path) -> Option<Svg> {
    load_vitral_svg_with(path, root, None)
}

fn load_vitral_svg_with(path: &Path, root: &Path, logger: Option<&ErrorLogger>) -> Option<Svg> {
    let resolved = confined_path(path, root)?;
    let metadata = std::fs::metadata(&resolved).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_ICON_BYTES {
        return None;
    }
    let bytes = std::fs::read(&resolved).ok()?;
    match Svg::from_bytes(&bytes) {
        Ok(svg) => Some(svg),
        Err(error) => {
            let message = format!("failed to parse SVG icon: {error}");
            if let Some(logger) = logger {
                logger.record(ErrorSeverity::Low, "vitral.icons", &message);
            } else {
                error_log::record(ErrorSeverity::Low, "vitral.icons", &message);
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const SAMPLE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#fff"/></svg>"##;

    #[test]
    fn loads_valid_svg_inside_root_and_rejects_path_traversal() {
        let root = crate::test_support::TempDir::new();
        let outside = crate::test_support::TempDir::new();

        let inside_file = root.path().join("folder.svg");
        fs::write(&inside_file, SAMPLE_SVG).unwrap();

        let outside_file = outside.path().join("escape.svg");
        fs::write(&outside_file, SAMPLE_SVG).unwrap();

        let svg = load_vitral_svg(&inside_file, root.path()).expect("inside SVG should load");
        assert_eq!(svg.size().width, 16.0);
        assert_eq!(svg.size().height, 16.0);

        assert!(
            load_vitral_svg(&outside_file, root.path()).is_none(),
            "SVG outside theme root must be rejected"
        );
    }

    #[test]
    fn logs_low_severity_error_when_svg_is_malformed() {
        let root = crate::test_support::TempDir::new();
        let logs = crate::test_support::TempDir::new();
        let logger = ErrorLogger::new(logs.path().to_path_buf());

        let broken_file = root.path().join("broken.svg");
        fs::write(&broken_file, "<not-valid-svg").unwrap();

        assert!(load_vitral_svg_with(&broken_file, root.path(), Some(&logger)).is_none());
        let low_log = fs::read_to_string(logs.path().join("low.jsonl")).unwrap();
        assert!(low_log.contains("\"source\":\"vitral.icons\""));
    }

    #[test]
    fn parses_inline_svg_for_builtin_icons() {
        let svg = vitral_svg_from_str(SAMPLE_SVG).expect("inline SVG should parse");
        assert_eq!(svg.size().width, 16.0);
    }
}
