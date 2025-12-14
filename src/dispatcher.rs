use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

use bincode::{Decode, Encode, config::Configuration};

use crate::{error::RpcError, handler::Handler, messages::Message, provider::BackendProvider};

pub static DISPATCHER: LazyLock<Arc<Mutex<Dispatcher>>> =
    LazyLock::new(|| Arc::new(Mutex::new(Dispatcher::default())));

#[derive(Default)]
pub struct Dispatcher {
    handlers: HashMap<String, Handler>,
    provider: Option<Box<dyn BackendProvider>>,
    pub config: Configuration,
}

impl Dispatcher {
    pub fn register(&mut self, id: String, handler: Handler) {
        self.handlers.insert(id, handler);
    }

    // This dispatches the message to a local function and returns the value
    pub fn dispatch_local(
        &self,
        id: String,
        message_encoded: Vec<u8>,
    ) -> Result<Vec<u8>, RpcError> {
        let handler = self.handlers.get(&id).ok_or(RpcError::NoSuchProcedure)?;

        handler(self, message_encoded)
    }

    // This calls a remote function with through the provided message
    pub fn dispatch_remote<P, R>(&self, id: String, message: Message<P, R>) -> Result<R, RpcError>
    where
        P: Encode + Decode<()>,
        R: Encode + Decode<()>,
    {
        let provider = match self.provider {
            Some(ref provider) => provider,
            None => panic!("`brpc` has not yet been initialised!"),
        };

        let message_encoded =
            bincode::encode_to_vec(message, self.config).map_err(|_| RpcError::EncodeError)?;

        let response_encoded = provider.call_remote(id, message_encoded)?;

        Ok(bincode::decode_from_slice(&response_encoded, self.config)
            .map_err(|_| RpcError::MismatchedReturn)?
            .0)
    }
}
