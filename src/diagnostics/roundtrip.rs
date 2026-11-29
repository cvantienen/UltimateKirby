//! Legacy startup compatibility; ASMS timing now shares the unified worker.
/// Starting timing cannot bind a second socket or duplicate the stream.
#[allow(dead_code)]
pub(crate) fn start() {
    super::continuous::start();
}
