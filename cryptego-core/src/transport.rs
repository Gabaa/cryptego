use serde::{de::DeserializeOwned, Serialize};

pub trait Transport {
    type Error: std::error::Error;

    // TODO: define all allowed messages in enum and just receive the next one. make it up to the
    //  protocol to handle out-of-order messages.
    fn recv<T: DeserializeOwned>(&mut self) -> Result<T, Self::Error>;
    fn send<T: Serialize>(&mut self, message: &T) -> Result<(), Self::Error>;
}
