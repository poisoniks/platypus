//! Plain-data architectural policy extracted from `ARCHITECTURE.md`
//! frontmatter and `.platypus/architecture.json`, shared across `foundation`,
//! `core`, `detect`, and `hook` without filesystem dependencies in `core`.

/// Machine-readable architectural conventions parsed from `ARCHITECTURE.md`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ArchitecturePolicy {
    pub present: bool,
    pub source_path: Option<String>,
    pub sidecar_path: Option<String>,
    pub md_newer_than_json: bool,
    pub root_dir: Option<String>,
    pub topology: Option<String>,
    pub api_style: Option<String>,
    pub api_versioning: Option<String>,
    pub api_pagination: Option<String>,
    pub api_error_envelope: Option<String>,
    pub primary_store: Option<String>,
    pub id_format: Option<String>,
    pub migrations: Option<String>,
    /// Ordered innermost-to-outermost layers, e.g.
    /// `["domain", "application", "infrastructure", "transport"]`.
    /// A file in layer `i` may only import layers `j <= i`.
    pub layers_order: Vec<String>,
    pub logging: Option<String>,
    pub tracing: Option<String>,
    pub default_timeout_ms: Option<u64>,
}

impl ArchitecturePolicy {
    /// True when `layers.order` defines at least two layers to enforce.
    pub fn has_layers(&self) -> bool {
        self.present && self.layers_order.len() >= 2
    }

    /// True when `ARCHITECTURE.md` declares at least one enforceable
    /// convention for `architecture-token-drift`.
    pub fn has_conventions(&self) -> bool {
        self.present
            && (self.api_pagination.is_some()
                || self.api_error_envelope.is_some()
                || self.id_format.is_some()
                || self.logging.is_some()
                || self.default_timeout_ms.is_some()
                || self.migrations.is_some()
                || self.primary_store.is_some())
    }

    /// Return `(index, layer_name)` for the deepest/most-specific path segment
    /// in `file_path` matching `layers_order` (case-insensitive), or `None`.
    pub fn layer_for_path(&self, file_path: &str) -> Option<(usize, &str)> {
        if self.layers_order.is_empty() {
            return None;
        }
        let normalized = file_path.replace('\\', "/");
        // Walk path segments from innermost directory up to root, skipping the filename itself
        // unless a file is directly named after a layer (e.g. `domain.ts`).
        let segments: Vec<&str> = normalized
            .split('/')
            .filter(|s| !s.is_empty() && *s != ".")
            .collect();
        if segments.is_empty() {
            return None;
        }
        let dir_segments = if segments.len() > 1 {
            &segments[..segments.len() - 1]
        } else {
            &segments[..]
        };
        for seg in dir_segments.iter().rev() {
            let lower = seg.to_ascii_lowercase();
            if let Some((idx, layer)) = self
                .layers_order
                .iter()
                .enumerate()
                .find(|(_, l)| l.to_ascii_lowercase() == lower)
            {
                return Some((idx, layer.as_str()));
            }
        }
        // Fallback: check stem of filename if directory didn't match (e.g., `src/domain.ts`)
        if let Some(last) = segments.last() {
            let stem = last.split('.').next().unwrap_or(last).to_ascii_lowercase();
            if let Some((idx, layer)) = self
                .layers_order
                .iter()
                .enumerate()
                .find(|(_, l)| l.to_ascii_lowercase() == stem)
            {
                return Some((idx, layer.as_str()));
            }
        }
        None
    }

    /// Resolve a relative/module import specifier from `from_file` against `layers_order`.
    pub fn layer_for_import(&self, from_file: &str, specifier: &str) -> Option<(usize, &str)> {
        let spec = specifier.replace('\\', "/");
        // For relative imports (`./...`, `../...`), resolve against `from_file`'s directory first
        if spec.starts_with('.') {
            let from_norm = from_file.replace('\\', "/");
            let mut parts: Vec<&str> = from_norm
                .split('/')
                .filter(|s| !s.is_empty() && *s != ".")
                .collect();
            if !parts.is_empty() {
                parts.pop(); // drop current filename
            }
            for seg in spec.split('/') {
                match seg {
                    "" | "." => {}
                    ".." => {
                        parts.pop();
                    }
                    other => parts.push(other),
                }
            }
            let resolved = parts.join("/");
            return self.layer_for_path(&resolved);
        }
        // For aliased/package-relative imports (e.g. `@/infrastructure/db`, `app.transport.routes`),
        // match segment names directly.
        let normalized = spec.replace('.', "/");
        self.layer_for_path(&normalized)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_policy() -> ArchitecturePolicy {
        ArchitecturePolicy {
            present: true,
            layers_order: vec![
                "domain".into(),
                "application".into(),
                "infrastructure".into(),
                "transport".into(),
            ],
            api_pagination: Some("cursor".into()),
            ..Default::default()
        }
    }

    #[test]
    fn resolves_layer_from_path_and_relative_imports() {
        let p = sample_policy();
        assert!(p.has_layers());
        assert!(p.has_conventions());
        assert_eq!(
            p.layer_for_path("src/domain/order.ts"),
            Some((0, "domain"))
        );
        assert_eq!(
            p.layer_for_path("src/transport/orders.controller.ts"),
            Some((3, "transport"))
        );
        assert_eq!(
            p.layer_for_import("src/domain/order.ts", "../infrastructure/prisma"),
            Some((2, "infrastructure"))
        );
        assert_eq!(
            p.layer_for_import("src/application/place-order.ts", "../domain/order"),
            Some((0, "domain"))
        );
        assert_eq!(
            p.layer_for_import("src/domain/order.py", "app.transport.routes"),
            Some((3, "transport"))
        );
    }
}
