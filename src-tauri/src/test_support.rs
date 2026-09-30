/// SQLite closes its worker threads asynchronously on Windows. Cleanup retries only
/// sharing violations, after pools have been explicitly closed by each test.
pub async fn remove_test_dir(root: &std::path::Path) {
    for attempt in 0..20 {
        match std::fs::remove_dir_all(root) {
            Ok(()) => return,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) if e.raw_os_error() == Some(32) && attempt < 19 => {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            Err(e) => panic!("cleanup {}: {e}", root.display()),
        }
    }
}
