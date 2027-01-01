//! Validates vendored `gpui_renderer_d3d11` precompiled shaders in the workspace.

const GPUI_RENDERER_D3D11_VERSION: &str = "0.3.0";

const SHADER_OBJECT_NAMES: [&str; 16] = [
    "quad_vs.cso",
    "quad_ps.cso",
    "opaque_quad_vs.cso",
    "opaque_quad_ps.cso",
    "shadow_vs.cso",
    "shadow_ps.cso",
    "path_tile_vs.cso",
    "path_tile_ps.cso",
    "underline_vs.cso",
    "underline_ps.cso",
    "monochrome_sprite_vs.cso",
    "monochrome_sprite_ps.cso",
    "subpixel_sprite_vs.cso",
    "subpixel_sprite_ps.cso",
    "polychrome_sprite_vs.cso",
    "polychrome_sprite_ps.cso",
];

fn shaders_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/d3d11-shaders")
        .join(GPUI_RENDERER_D3D11_VERSION)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn vendored_d3d11_shaders_exist_with_dxbc_magic() {
        let dir = shaders_dir();
        assert!(
            dir.is_dir(),
            "missing shader bundle directory: {}",
            dir.display()
        );

        for name in SHADER_OBJECT_NAMES {
            let path = dir.join(name);
            assert!(path.is_file(), "missing shader file: {}", path.display());

            let bytes = fs::read(&path).unwrap_or_else(|e| {
                panic!("failed to read {}: {e}", path.display());
            });
            assert!(
                bytes.len() > 100,
                "{} too small ({} bytes)",
                name,
                bytes.len()
            );
            assert_eq!(
                &bytes[..4],
                b"DXBC",
                "{} does not start with DXBC magic",
                name
            );
        }
    }
}
