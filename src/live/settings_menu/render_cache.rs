fn render_snapshot(
    published: &Mutex<Option<Arc<Snapshot>>>,
    retained: &mut Option<Arc<Snapshot>>,
) -> Option<Arc<Snapshot>> {
    if let Ok(current) = published.try_lock() {
        *retained = current.clone();
    }
    retained.clone()
}
