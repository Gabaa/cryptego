pub struct Commitment<T> {
    value: Option<T>,
}

impl<T> Commitment<T> {
    pub fn is_opened(&self) -> bool {
        self.value.is_some()
    }
}
