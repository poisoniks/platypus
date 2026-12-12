//! File ecosystem classification for the v1 backend detector.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileKind {
    TypeScript,
    JavaScript,
    Python,
    Sql,
    Prisma,
    OpenApi,
    GraphQl,
    Dockerfile,
    EnvFile,
    Unknown,
}

impl FileKind {
    pub fn is_code(self) -> bool {
        matches!(
            self,
            FileKind::TypeScript | FileKind::JavaScript | FileKind::Python
        )
    }
}

/// Extract the lowercased basename of `file_path`.
pub fn basename_lower(file_path: &str) -> String {
    let norm = file_path.replace('\\', "/");
    let base = norm.rsplit('/').next().unwrap_or(&norm);
    base.to_ascii_lowercase()
}

/// Extract the lowercased extension (including leading `.`) of `file_path`.
pub fn ext_lower(file_path: &str) -> String {
    let base = basename_lower(file_path);
    match base.rfind('.') {
        Some(idx) if idx > 0 => base[idx..].to_string(),
        _ => String::new(),
    }
}

/// Classify a file path into its v1 backend ecosystem.
pub fn classify_file(file_path: &str) -> FileKind {
    let base = basename_lower(file_path);
    let ext = ext_lower(file_path);

    if base.starts_with(".env") {
        return FileKind::EnvFile;
    }
    if base.starts_with("dockerfile")
        || base.starts_with("containerfile")
        || matches!(ext.as_str(), ".dockerfile" | ".containerfile")
    {
        return FileKind::Dockerfile;
    }
    if (base.starts_with("openapi") || base.starts_with("swagger"))
        && matches!(ext.as_str(), ".yaml" | ".yml" | ".json")
    {
        return FileKind::OpenApi;
    }

    match ext.as_str() {
        ".ts" | ".mts" | ".cts" => FileKind::TypeScript,
        ".js" | ".mjs" | ".cjs" => FileKind::JavaScript,
        ".py" => FileKind::Python,
        ".sql" => FileKind::Sql,
        ".prisma" => FileKind::Prisma,
        ".graphql" | ".gql" => FileKind::GraphQl,
        _ => FileKind::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_v1_ecosystems() {
        assert_eq!(classify_file("src/orders.ts"), FileKind::TypeScript);
        assert_eq!(classify_file("src/worker.mts"), FileKind::TypeScript);
        assert_eq!(classify_file("src/index.mjs"), FileKind::JavaScript);
        assert_eq!(classify_file("app/routes.py"), FileKind::Python);
        assert_eq!(classify_file("migrations/001.sql"), FileKind::Sql);
        assert_eq!(classify_file("prisma/schema.prisma"), FileKind::Prisma);
        assert_eq!(classify_file("api/openapi.yaml"), FileKind::OpenApi);
        assert_eq!(classify_file("swagger.json"), FileKind::OpenApi);
        assert_eq!(classify_file("schema.graphql"), FileKind::GraphQl);
        assert_eq!(classify_file("Dockerfile"), FileKind::Dockerfile);
        assert_eq!(classify_file("api.dockerfile"), FileKind::Dockerfile);
        assert_eq!(classify_file(".env.example"), FileKind::EnvFile);
        assert_eq!(classify_file("src/App.tsx"), FileKind::Unknown);
    }
}
