// Провайдер индекса Windows Search (переносится из WindowsSearchProvider.cs).
// Использует COM-интерфейс Search.CollatorDSO. Реализация в следующем шаге.

#[allow(dead_code)]
pub struct WindowsSearchProvider;

impl WindowsSearchProvider {
    pub fn new() -> Self {
        Self
    }
}

impl Default for WindowsSearchProvider {
    fn default() -> Self {
        Self::new()
    }
}