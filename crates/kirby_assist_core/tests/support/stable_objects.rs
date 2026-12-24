/// Native stubs retain raw pointers to live entries across vector growth and reordering.
#[allow(clippy::vec_box, reason = "moving the objects invalidates native pointers")]
pub type StableObjects<T> = Vec<Box<T>>;
