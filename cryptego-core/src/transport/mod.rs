use serde::{de::DeserializeOwned, Serialize};

pub trait Transport {
    type Error: std::error::Error;

    fn recv<T: DeserializeOwned>(&mut self) -> Result<T, Self::Error>;
    fn send<T: Serialize>(&mut self, message: &T) -> Result<(), Self::Error>;
}
