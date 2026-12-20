/// Проверка, что операции с файлами не выходят за пределы разрешённых корней.
pub struct PathGuard;

impl PathGuard {
    /// Запрещённые корни по умолчанию.
    #[allow(dead_code)]
    pub fn forbidden_roots() -> Vec<String> {
        vec![
            "C:\\Windows".into(),
            "C:\\Program Files".into(),
            "C:\\Program Files (x86)".into(),
        ]
    }

    /// True, если путь находится внутри одного из разрешённых корней.
    pub fn is_allowed(path: &str, allowed_roots: &[String]) -> bool {
        if path.is_empty() {
            return false;
        }

        let normalized = path.trim_end_matches(['\\', '/']);
        allowed_roots
            .iter()
            .any(|root| {
                let root = root.trim_end_matches(['\\', '/']);
                if root.is_empty() {
                    return false;
                }
                normalized.eq_ignore_ascii_case(root)
                    || normalized.to_lowercase().starts_with(&root.to_lowercase())
                    && (normalized.len() > root.len())
                    && (normalized.as_bytes().get(root.len()) == Some(&b'\\')
                        || normalized.as_bytes().get(root.len()) == Some(&b'/'))
            })
    }

    /// True, если путь входит в запрещённый корень.
    #[allow(dead_code)]
    pub fn is_forbidden(path: &str) -> bool {
        Self::forbidden_roots()
            .iter()
            .any(|root| path.to_lowercase().starts_with(&root.to_lowercase()))
    }
}